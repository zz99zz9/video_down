use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::process::Stdio;
use std::sync::Mutex;
use tauri::{Emitter, State};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use uuid::Uuid;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoInfo {
    pub id: String,
    pub title: String,
    pub thumbnail: String,
    pub duration: f64,
    pub formats: Vec<FormatInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormatInfo {
    pub format_id: String,
    pub ext: String,
    pub resolution: Option<String>,
    pub filesize: Option<u64>,
    pub format_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub task_id: String,
    pub progress: f64,
    pub speed: String,
    pub eta: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadResult {
    pub task_id: String,
    pub success: bool,
    pub output_path: Option<String>,
    pub error: Option<String>,
}

pub struct AppState {
    pub downloads: Mutex<HashMap<String, DownloadStatus>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadStatus {
    pub progress: f64,
    pub speed: String,
    pub eta: String,
    pub status: String,
    pub output_path: Option<String>,
}

fn find_yt_dlp() -> String {
    // Try common yt-dlp locations
    let possible_paths = [
        "yt-dlp",
        "C:\\Users\\46594\\AppData\\Local\\Programs\\Python\\Python313\\Scripts\\yt-dlp.exe",
        "C:\\Users\\46594\\AppData\\Local\\Programs\\Python\\Python312\\Scripts\\yt-dlp.exe",
        "C:\\Users\\46594\\AppData\\Local\\Programs\\Python\\Python311\\Scripts\\yt-dlp.exe",
    ];

    for path in &possible_paths {
        log::info!("Checking yt-dlp at: {}", path);
        match std::process::Command::new(path)
            .arg("--version")
            .output()
        {
            Ok(output) => {
                if output.status.success() {
                    let version = String::from_utf8_lossy(&output.stdout);
                    log::info!("Found yt-dlp at {}: {}", path, version.trim());
                    return path.to_string();
                }
            }
            Err(e) => {
                log::warn!("Failed to run {}: {}", path, e);
            }
        }
    }
    log::warn!("yt-dlp not found in any location, using default");
    "yt-dlp".to_string()
}

#[tauri::command]
async fn get_video_info(url: String) -> Result<VideoInfo, String> {
    log::info!("Getting video info for URL (len={}): {}", url.len(), url);

    let ytdlp = find_yt_dlp();
    log::info!("Using yt-dlp at: {}", ytdlp);

    log::info!("Executing yt-dlp with URL...");
    let output = Command::new(&ytdlp)
        .args(["--dump-json", "--no-playlist", &url])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .await
        .map_err(|e| {
            log::error!("yt-dlp execution error: {}", e);
            format!("Failed to execute yt-dlp: {}. Make sure yt-dlp is installed.", e)
        })?;

    log::info!("yt-dlp output status: {}", output.status);
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        log::error!("yt-dlp stderr: {}", stderr);
        return Err(format!("yt-dlp failed: {}", stderr));
    }

    let stdout_len = output.stdout.len();
    log::info!("yt-dlp stdout length: {}", stdout_len);

    let json_str = String::from_utf8_lossy(&output.stdout);
    log::info!("Parsing JSON (len={})...", json_str.len());

    let data: serde_json::Value = serde_json::from_str(&json_str)
        .map_err(|e| {
            log::error!("JSON parse error: {}", e);
            format!("Failed to parse video info: {}", e)
        })?;

    log::info!("Successfully parsed video info: {}", data["title"].as_str().unwrap_or("unknown"));

    let formats: Vec<FormatInfo> = data["formats"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|f| {
                    let resolution = f["resolution"].as_str().map(|s| s.to_string());
                    let height = f["height"].as_i64();
                    // Filter out audio-only formats and formats without resolution
                    let has_video = f["vcodec"].as_str().map(|v| v != "none").unwrap_or(false);

                    if !has_video && resolution.is_none() {
                        return None;
                    }

                    // Skip 1080p formats as they often require premium on Chinese video sites
                    let res_for_check = resolution.clone().or_else(|| height.map(|h| format!("{}p", h)));
                    if let Some(ref res) = res_for_check {
                        if res.contains("1080") {
                            return None;
                        }
                    }

                    Some(FormatInfo {
                        format_id: f["format_id"].as_str().unwrap_or("unknown").to_string(),
                        ext: f["ext"].as_str().unwrap_or("mp4").to_string(),
                        resolution: res_for_check,
                        filesize: f["filesize"].as_u64().or(f["filesize_approx"].as_u64()),
                        format_note: f["format_note"].as_str().map(|s| s.to_string()),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let video_id = data["id"].as_str().unwrap_or("unknown").to_string();

    // Fetch thumbnail and convert to base64 data URL
    let thumbnail_url = data["thumbnail"].as_str().unwrap_or("");
    let thumbnail = if !thumbnail_url.is_empty() {
        match fetch_thumbnail_as_base64(thumbnail_url).await {
            Ok(data_url) => data_url,
            Err(e) => {
                log::warn!("Failed to fetch thumbnail: {}, using original URL", e);
                thumbnail_url.to_string()
            }
        }
    } else {
        String::new()
    };

    Ok(VideoInfo {
        id: video_id,
        title: data["title"].as_str().unwrap_or("Unknown").to_string(),
        thumbnail,
        duration: data["duration"].as_f64().unwrap_or(0.0),
        formats,
    })
}

async fn fetch_thumbnail_as_base64(url: &str) -> Result<String, String> {
    let client = Client::builder()
        .referer(true)
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
        .build()
        .map_err(|e| e.to_string())?;

    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch thumbnail: {}", e))?;

    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("image/jpeg")
        .to_string();

    let bytes = response
        .bytes()
        .await
        .map_err(|e| format!("Failed to read thumbnail bytes: {}", e))?;

    let base64_data = STANDARD.encode(&bytes);
    Ok(format!("data:{};base64,{}", content_type, base64_data))
}

#[tauri::command]
async fn download_video(
    app: tauri::AppHandle,
    url: String,
    format_id: String,
    output_dir: String,
    task_id: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    log::info!("Starting download for task: {}", task_id);

    {
        let mut downloads = state.downloads.lock().unwrap();
        downloads.insert(task_id.clone(), DownloadStatus {
            progress: 0.0,
            speed: "0B".to_string(),
            eta: "--:--".to_string(),
            status: "downloading".to_string(),
            output_path: None,
        });
    }

    let output_path = format!("{}/%(title)s.%(ext)s", output_dir);
    let ytdlp = find_yt_dlp();

    let mut child = Command::new(&ytdlp)
        .args([
            "-f", &format_id,
            "-o", &output_path,
            "--no-playlist",
            "--newline",
            &url,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Failed to start yt-dlp: {}", e))?;

    let stdout = child.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout).lines();

    let app_clone = app.clone();
    let task_id_clone = task_id.clone();

    tokio::spawn(async move {
        while let Ok(Some(line)) = reader.next_line().await {
            log::info!("yt-dlp output: {}", line);
            if line.contains("100%") {
                let progress = DownloadProgress {
                    task_id: task_id_clone.clone(),
                    progress: 100.0,
                    speed: "Done".to_string(),
                    eta: "00:00".to_string(),
                    status: "completed".to_string(),
                };
                let _ = app_clone.emit("download-progress", progress);
            }
        }
    });

    let status = child.wait().await.map_err(|e| format!("Download failed: {}", e))?;

    {
        let mut downloads = state.downloads.lock().unwrap();
        if let Some(download) = downloads.get_mut(&task_id) {
            download.status = if status.success() {
                "completed".to_string()
            } else {
                "error".to_string()
            };
            download.progress = if status.success() { 100.0 } else { 0.0 };
        }
    }

    if !status.success() {
        return Err("Download failed".to_string());
    }

    Ok(())
}

#[tauri::command]
fn get_download_status(task_id: String, state: State<'_, AppState>) -> Option<DownloadStatus> {
    let downloads = state.downloads.lock().unwrap();
    downloads.get(&task_id).cloned()
}

#[tauri::command]
fn generate_task_id() -> String {
    Uuid::new_v4().to_string()
}

#[tauri::command]
fn check_yt_dlp() -> Result<String, String> {
    let ytdlp = find_yt_dlp();
    std::process::Command::new(&ytdlp)
        .arg("--version")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|output| {
            if output.status.success() {
                String::from_utf8_lossy(&output.stdout).trim().to_string()
            } else {
                "not found".to_string()
            }
        })
        .map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    log::info!("Starting VideoDownloader application");

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .manage(AppState {
            downloads: Mutex::new(HashMap::new()),
        })
        .invoke_handler(tauri::generate_handler![
            get_video_info,
            download_video,
            get_download_status,
            generate_task_id,
            check_yt_dlp
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
