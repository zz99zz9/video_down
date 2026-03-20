use clap::Parser;
use serde::Deserialize;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncReadExt};

#[derive(Debug, Deserialize)]
struct VideoInfo {
    id: String,
    title: String,
    thumbnail: String,
    duration: f64,
    formats: Vec<FormatInfo>,
}

#[derive(Debug, Deserialize)]
struct FormatInfo {
    format_id: String,
    ext: String,
    resolution: Option<String>,
    filesize: Option<u64>,
}

#[derive(Parser, Debug)]
#[command(author, version, about = "Video Downloader CLI")]
struct Args {
    /// Video URL to parse
    #[arg(short, long)]
    url: Option<String>,

    /// Download the video with the specified format ID
    #[arg(short, long)]
    download: Option<String>,

    /// Output directory (default: current directory)
    #[arg(short, long, default_value = ".")]
    output: String,
}

fn find_yt_dlp() -> String {
    let paths = [
        "yt-dlp",
        "C:\\Users\\46594\\AppData\\Local\\Programs\\Python\\Python313\\Scripts\\yt-dlp.exe",
    ];

    for path in &paths {
        if std::process::Command::new(path)
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            println!("Found yt-dlp at: {}", path);
            return path.to_string();
        }
    }
    "yt-dlp".to_string()
}

async fn parse_video(url: &str) -> Result<VideoInfo, String> {
    let ytdlp = find_yt_dlp();

    println!("Parsing URL: {}", url);

    let output = tokio::process::Command::new(&ytdlp)
        .args(["--dump-json", "--no-playlist", url])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|e| format!("Failed to run yt-dlp: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("yt-dlp failed: {}", stderr));
    }

    let json_str = String::from_utf8_lossy(&output.stdout);
    let data: serde_json::Value = serde_json::from_str(&json_str)
        .map_err(|e| format!("Failed to parse JSON: {}\nJSON: {}", e, &json_str[..json_str.len().min(200)]))?;

    let formats: Vec<FormatInfo> = data["formats"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|f| {
                    Some(FormatInfo {
                        format_id: f["format_id"].as_str().unwrap_or("").to_string(),
                        ext: f["ext"].as_str().unwrap_or("mp4").to_string(),
                        resolution: f["resolution"].as_str().map(|s| s.to_string())
                            .or_else(|| f["height"].as_i64().map(|h| format!("{}p", h))),
                        filesize: f["filesize"].as_u64().or(f["filesize_approx"].as_u64()),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(VideoInfo {
        id: data["id"].as_str().unwrap_or("").to_string(),
        title: data["title"].as_str().unwrap_or("Unknown").to_string(),
        thumbnail: data["thumbnail"].as_str().unwrap_or("").to_string(),
        duration: data["duration"].as_f64().unwrap_or(0.0),
        formats,
    })
}

async fn download_video(url: &str, format_id: &str, output_dir: &str) -> Result<(), String> {
    let ytdlp = find_yt_dlp();
    let output_path = format!("{}/%(title)s.%(ext)s", output_dir);

    println!("Downloading: {}", url);
    println!("Format: {}", format_id);
    println!("Output: {}", output_path);

    let mut child = tokio::process::Command::new(&ytdlp)
        .args([
            "-f", format_id,
            "-o", &output_path,
            "--no-playlist",
            url,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to start yt-dlp: {}", e))?;

    let stdout = child.stdout.take().unwrap();
    let mut reader = tokio::io::BufReader::new(stdout).lines();

    tokio::spawn(async move {
        while let Ok(Some(line)) = reader.next_line().await {
            println!("{}", line);
        }
    });

    let status = child.wait().await.map_err(|e| format!("Download failed: {}", e))?;

    if !status.success() {
        return Err("Download process failed".to_string());
    }

    println!("Download completed!");
    Ok(())
}

fn format_duration(seconds: f64) -> String {
    let h = (seconds / 3600.0).floor() as u32;
    let m = ((seconds % 3600.0) / 60.0).floor() as u32;
    let s = (seconds % 60.0).floor() as u32;

    if h > 0 {
        format!("{}:{:02}:{:02}", h, m, s)
    } else {
        format!("{}:{:02}", m, s)
    }
}

fn main() {
    let args = Args::parse();

    // If no URL provided, print help
    if args.url.is_none() && args.download.is_none() {
        println!("Video Downloader CLI\n");
        println!("Usage:");
        println!("  video-downloader-cli --url <URL>     Parse video info");
        println!("  video-downloader-cli --download <URL> [--format <id>] [--output <dir>]");
        println!("\nExample:");
        println!("  video-downloader-cli --url 'https://www.youtube.com/watch?v=...'");
        return;
    }

    // Handle download command
    if let Some(url) = &args.download {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            match download_video(url, "best", &args.output).await {
                Ok(_) => println!("\nSuccess!"),
                Err(e) => {
                    eprintln!("\nError: {}", e);
                    std::process::exit(1);
                }
            }
        });
        return;
    }

    // Parse URL
    if let Some(url) = args.url {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            match parse_video(&url).await {
                Ok(info) => {
                    println!("\n=== Video Info ===");
                    println!("ID: {}", info.id);
                    println!("Title: {}", info.title);
                    println!("Duration: {}", format_duration(info.duration));
                    println!("Thumbnail: {}", info.thumbnail);
                    println!("\n=== Available Formats ===");

                    // Filter and deduplicate formats by resolution
                    let mut seen_resolutions = std::collections::HashSet::new();
                    for fmt in &info.formats {
                        if let Some(ref res) = fmt.resolution {
                            if seen_resolutions.contains(res) {
                                continue;
                            }
                            seen_resolutions.insert(res.clone());

                            let size = fmt.filesize
                                .map(|s| format!(" ({:.1} MB)", s as f64 / 1024.0 / 1024.0))
                                .unwrap_or_default();

                            println!("  {} [{}]{} - {}", fmt.format_id, res, size, fmt.ext);
                        }
                    }

                    println!("\nTo download, run:");
                    println!("  video-downloader-cli --download '{}'", url);
                }
                Err(e) => {
                    eprintln!("\nError: {}", e);
                    std::process::exit(1);
                }
            }
        });
    }
}
