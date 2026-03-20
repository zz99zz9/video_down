#!/usr/bin/env python3
"""Video Downloader GUI using CustomTkinter and yt-dlp"""

import customtkinter as ctk
import subprocess
import json
import threading
import os
import sys

ctk.set_appearance_mode("dark")
ctk.set_default_color_theme("blue")

class VideoDownloader(ctk.CTk):
    def __init__(self):
        super().__init__()
        self.title("VideoDownloader")
        self.geometry("1000x650")

        self.url_var = ctk.StringVar()
        self.download_path = ctk.StringVar(value=os.path.expanduser("~/Downloads"))
        self.video_info = None
        self.selected_format = None
        self.format_options = []
        self.is_downloading = False

        self.setup_ui()
        self.check_ytdlp()

    def setup_ui(self):
        self.grid_columnconfigure(1, weight=1)
        self.grid_rowconfigure(0, weight=1)

        # ===== LEFT PANEL =====
        left_frame = ctk.CTkFrame(self, corner_radius=0)
        left_frame.grid(row=0, column=0, sticky="nsew")
        left_frame.grid_rowconfigure(2, weight=1)

        # URL Input Section
        url_frame = ctk.CTkFrame(left_frame)
        url_frame.grid(row=0, column=0, sticky="ew", padx=15, pady=15)

        ctk.CTkLabel(url_frame, text="Video URL", font=ctk.CTkFont(weight="bold")).pack(anchor="w")
        url_entry = ctk.CTkEntry(url_frame, textvariable=self.url_var, placeholder_text="Paste video URL here...")
        url_entry.pack(fill="x", pady=(8, 0))
        url_entry.bind('<Return>', lambda e: self.parse_url())

        self.parse_btn = ctk.CTkButton(url_frame, text="Parse", command=self.parse_url, height=35)
        self.parse_btn.pack(fill="x", pady=(8, 0))

        # Preview Section
        preview_frame = ctk.CTkFrame(left_frame)
        preview_frame.grid(row=1, column=0, sticky="ew", padx=15, pady=(0, 15))

        ctk.CTkLabel(preview_frame, text="Video Preview", font=ctk.CTkFont(weight="bold")).pack(anchor="w")
        self.preview_title = ctk.CTkLabel(preview_frame, text="Parse a video to see details", text_color="gray")
        self.preview_title.pack(anchor="w", pady=(8, 4))

        # Format Selection
        format_frame = ctk.CTkFrame(left_frame)
        format_frame.grid(row=2, column=0, sticky="ew", padx=15, pady=(0, 15))

        ctk.CTkLabel(format_frame, text="Select Format", font=ctk.CTkFont(weight="bold")).pack(anchor="w")
        self.format_combo = ctk.CTkComboBox(format_frame, values=["Parse a video first"], state="readonly", command=self.on_format_selected)
        self.format_combo.pack(fill="x", pady=(8, 0))

        self.download_btn = ctk.CTkButton(left_frame, text="Download", command=self.start_download, height=40, font=ctk.CTkFont(size=14, weight="bold"), state="disabled")
        self.download_btn.grid(row=3, column=0, sticky="ew", padx=15, pady=(0, 15))

        # ===== RIGHT PANEL =====
        right_frame = ctk.CTkFrame(self, corner_radius=0)
        right_frame.grid(row=0, column=1, sticky="nsew")
        right_frame.grid_rowconfigure(2, weight=1)
        right_frame.grid_columnconfigure(0, weight=1)

        # Settings Bar
        settings_bar = ctk.CTkFrame(right_frame, height=50)
        settings_bar.grid(row=0, column=0, sticky="ew")
        settings_bar.grid_propagate(False)

        ctk.CTkLabel(settings_bar, text="Download Path:").pack(side="left", padx=(15, 5))
        ctk.CTkEntry(settings_bar, textvariable=self.download_path, width=350, height=30).pack(side="left", padx=(0, 5))
        ctk.CTkButton(settings_bar, text="Browse", command=self.browse_folder, width=80, height=30).pack(side="left", padx=(0, 15))

        self.yt_dlp_status = ctk.CTkLabel(settings_bar, text="yt-dlp: Checking...", text_color="gray")
        self.yt_dlp_status.pack(side="left")

        # Log Section
        log_frame = ctk.CTkFrame(right_frame)
        log_frame.grid(row=2, column=0, sticky="nsew", padx=15, pady=15)

        ctk.CTkLabel(log_frame, text="Progress", font=ctk.CTkFont(weight="bold")).pack(anchor="w", pady=(10, 5))

        self.progress_bar = ctk.CTkProgressBar(log_frame, height=8)
        self.progress_bar.pack(fill="x", pady=(0, 10))
        self.progress_bar.set(0)

        self.progress_label = ctk.CTkLabel(log_frame, text="", text_color="gray")
        self.progress_label.pack(anchor="w")

        self.log_text = ctk.CTkTextbox(log_frame, font=("Consolas", 11))
        self.log_text.pack(fill="both", expand=True)

    def check_ytdlp(self):
        try:
            result = subprocess.run(["yt-dlp", "--version"], capture_output=True, text=True, timeout=5)
            if result.returncode == 0:
                self.yt_dlp_status.configure(text=f"yt-dlp: {result.stdout.strip()}", text_color="green")
                self.log(f"yt-dlp {result.stdout.strip()} ready")
            else:
                self.yt_dlp_status.configure(text="yt-dlp: Not found", text_color="red")
        except:
            self.yt_dlp_status.configure(text="yt-dlp: Not found", text_color="red")

    def log(self, msg):
        self.log_text.insert("end", msg + "\n")
        self.log_text.see("end")

    def browse_folder(self):
        from tkinter import filedialog
        folder = filedialog.askdirectory()
        if folder:
            self.download_path.set(folder)

    def parse_url(self):
        url = self.url_var.get().strip()
        if not url:
            return

        self.parse_btn.configure(state="disabled", text="Parsing...")
        self.log(f"[INFO] Parsing: {url}")

        def do_parse():
            try:
                result = subprocess.run(
                    ["yt-dlp", "--dump-json", "--no-playlist", url],
                    capture_output=True, text=True, timeout=30
                )
                if result.returncode != 0:
                    self.after(0, lambda: self.log(f"[ERROR] {result.stderr}"))
                    return

                data = json.loads(result.stdout)
                self.video_info = {
                    "title": data.get("title", "Unknown"),
                    "thumbnail": data.get("thumbnail", ""),
                    "duration": data.get("duration", 0),
                    "formats": data.get("formats", [])
                }

                self.after(0, self.update_preview)
            except Exception as e:
                self.after(0, lambda: self.log(f"[ERROR] {e}"))
            finally:
                self.after(0, lambda: self.parse_btn.configure(state="normal", text="Parse"))

        threading.Thread(target=do_parse, daemon=True).start()

    def update_preview(self):
        self.preview_title.configure(text=self.video_info["title"])
        self.log(f"[INFO] Title: {self.video_info['title']}")
        self.log(f"[INFO] Duration: {self.format_duration(self.video_info['duration'])}")

        available = []
        seen_res = set()

        for f in self.video_info["formats"]:
            height = f.get("height")
            vcodec = f.get("vcodec", "none")
            if vcodec == "none":
                continue
            if not height:
                continue
            res = f"{height}p"
            if res in seen_res:
                continue
            if "1080" in res:
                continue
            seen_res.add(res)
            filesize = f.get("filesize") or f.get("filesize_approx")
            size_str = f" ({filesize/1024/1024:.1f} MB)" if filesize else ""
            available.append((f"{res} - {f.get('ext', 'mp4')}{size_str}", f["format_id"]))

        for f in self.video_info["formats"]:
            if f.get("vcodec", "none") == "none":
                filesize = f.get("filesize") or f.get("filesize_approx")
                size_str = f" ({filesize/1024/1024:.1f} MB)" if filesize else ""
                available.append((f"Audio - {f.get('ext', 'm4a')}{size_str}", f["format_id"]))
                break

        self.format_options = available
        self.format_combo.configure(values=[f[0] for f in available])
        if available:
            self.format_combo.set(available[0][0])
            self.selected_format = available[0][1]
            self.download_btn.configure(state="normal")
            self.log(f"[INFO] Found {len(available)} formats")
        else:
            self.log("[WARNING] No available formats found")

    def on_format_selected(self, value):
        for display, fid in self.format_options:
            if display == value:
                self.selected_format = fid
                self.log(f"[INFO] Selected: {display}")
                break

    def format_duration(self, seconds):
        if not seconds:
            return "0:00"
        h = int(seconds // 3600)
        m = int((seconds % 3600) // 60)
        s = int(seconds % 60)
        if h > 0:
            return f"{h}:{m:02d}:{s:02d}"
        return f"{m}:{s:02d}"

    def start_download(self):
        if not self.video_info or not self.selected_format or self.is_downloading:
            return

        url = self.url_var.get().strip()
        output_dir = self.download_path.get()
        output_template = os.path.join(output_dir, "%(title)s.%(ext)s")

        self.is_downloading = True
        self.download_btn.configure(state="disabled", text="Downloading...")
        self.progress_bar.set(0)
        self.progress_label.configure(text="0%")
        self.log(f"[INFO] Downloading: {self.video_info['title']}")
        self.log(f"[INFO] Format: {self.selected_format}")

        def do_download():
            try:
                process = subprocess.Popen(
                    ["yt-dlp", "-f", self.selected_format, "-o", output_template,
                     "--no-playlist", "--newline", url],
                    stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True
                )

                for line in process.stdout:
                    line = line.strip()
                    if line:
                        self.after(0, lambda l=line: self.log(l))
                        if "%" in line and "Downloading" not in line:
                            try:
                                pct = float(line.split("%")[0].split()[-1])
                                self.after(0, lambda p=pct: (self.progress_bar.set(p/100), self.progress_label.configure(text=f"{p:.1f}%")) )
                            except:
                                pass

                process.wait()
                if process.returncode == 0:
                    self.after(0, lambda: self.log("[SUCCESS] Download completed!"))
                else:
                    self.after(0, lambda: self.log("[ERROR] Download failed"))

            except Exception as e:
                self.after(0, lambda: self.log(f"[ERROR] {e}"))
            finally:
                self.after(0, lambda: self.download_btn.configure(state="normal", text="Download"))
                self.is_downloading = False

        threading.Thread(target=do_download, daemon=True).start()

if __name__ == "__main__":
    app = VideoDownloader()
    app.mainloop()
