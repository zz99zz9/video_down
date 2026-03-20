const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { open } = window.__TAURI__.dialog;

// State
let currentVideoInfo = null;
let selectedFormatId = null;
let downloads = [];
let settings = {
    downloadPath: '',
    maxConcurrent: 2
};

// DOM Elements
const urlInput = document.getElementById('url-input');
const parseBtn = document.getElementById('parse-btn');
const downloadsList = document.getElementById('downloads-list');
const emptyState = document.getElementById('empty-state');
const previewPanel = document.getElementById('preview-panel');
const previewEmpty = document.getElementById('preview-empty');
const previewContent = document.getElementById('preview-content');
const videoThumbnail = document.getElementById('video-thumbnail');
const videoDuration = document.getElementById('video-duration');
const videoTitle = document.getElementById('video-title');
const formatGrid = document.getElementById('format-grid');
const downloadBtn = document.getElementById('download-btn');
const settingsBtn = document.getElementById('settings-btn');
const settingsModal = document.getElementById('settings-modal');
const closeSettingsBtn = document.getElementById('close-settings');
const downloadPathInput = document.getElementById('download-path');
const browseBtn = document.getElementById('browse-btn');
const maxConcurrentInput = document.getElementById('max-concurrent');
const ytdlpStatus = document.getElementById('ytdlp-status');

// Initialize
window.addEventListener('DOMContentLoaded', async () => {
    await checkYtDlp();
    await loadSettings();
    setupEventListeners();
    await startDownloadListener();
});

function setupEventListeners() {
    parseBtn.addEventListener('click', parseUrl);
    urlInput.addEventListener('keypress', (e) => {
        if (e.key === 'Enter') parseUrl();
    });
    downloadBtn.addEventListener('click', addToQueue);
    settingsBtn.addEventListener('click', openSettings);
    closeSettingsBtn.addEventListener('click', closeSettings);
    browseBtn.addEventListener('click', selectDownloadPath);
    maxConcurrentInput.addEventListener('change', saveMaxConcurrent);

    settingsModal.addEventListener('click', (e) => {
        if (e.target === settingsModal) closeSettings();
    });
}

async function checkYtDlp() {
    try {
        const version = await invoke('check_yt_dlp');
        if (version === 'not found') {
            ytdlpStatus.textContent = 'Not Installed';
            ytdlpStatus.className = 'status-badge error';
        } else {
            ytdlpStatus.textContent = `v${version}`;
            ytdlpStatus.className = 'status-badge success';
        }
    } catch (e) {
        ytdlpStatus.textContent = 'Not Found';
        ytdlpStatus.className = 'status-badge error';
    }
}

async function loadSettings() {
    // Default download path
    settings.downloadPath = 'C:\\Users\\Public\\Downloads';
    downloadPathInput.value = settings.downloadPath;
    maxConcurrentInput.value = settings.maxConcurrent;
}

async function saveMaxConcurrent() {
    settings.maxConcurrent = parseInt(maxConcurrentInput.value) || 2;
}

async function selectDownloadPath() {
    const selected = await open({
        directory: true,
        multiple: false,
        title: 'Select Download Folder'
    });

    if (selected) {
        settings.downloadPath = selected;
        downloadPathInput.value = selected;
    }
}

async function parseUrl() {
    const url = urlInput.value.trim();
    if (!url) return;

    console.log('parseUrl called with:', url);

    setLoading(parseBtn, true);

    try {
        console.log('Calling backend get_video_info...');
        currentVideoInfo = await invoke('get_video_info', { url });
        console.log('Video info received:', currentVideoInfo);
        showPreview(currentVideoInfo);
    } catch (e) {
        console.error('Parse error:', e);
        document.getElementById('video-title').textContent = 'Error: ' + e;
        previewEmpty.classList.add('hidden');
        previewContent.classList.remove('hidden');
        previewContent.classList.add('error');
    } finally {
        setLoading(parseBtn, false);
    }
}

function showPreview(info) {
    previewEmpty.classList.add('hidden');
    previewContent.classList.remove('hidden');

    videoTitle.textContent = info.title;
    videoThumbnail.src = info.thumbnail || '';
    videoDuration.textContent = formatDuration(info.duration);

    renderFormats(info.formats);
}

function renderFormats(formats) {
    formatGrid.innerHTML = '';

    // Filter and sort formats
    const videoFormats = formats.filter(f => f.resolution && !f.format_id.includes('audio'));
    const seen = new Set();
    const unique = [];

    for (const f of videoFormats) {
        if (!seen.has(f.resolution)) {
            seen.add(f.resolution);
            unique.push(f);
        }
    }

    unique.sort((a, b) => {
        const aHeight = parseInt(a.resolution) || 0;
        const bHeight = parseInt(b.resolution) || 0;
        return bHeight - aHeight;
    });

    // Also add best audio
    const audioFormat = formats.find(f => f.format_note === 'audio only' || (!f.resolution && f.ext === 'm4a'));

    unique.forEach((format, index) => {
        const div = document.createElement('div');
        div.className = 'format-option' + (index === 0 ? ' selected' : '');
        div.dataset.formatId = format.format_id;
        div.innerHTML = `
            <div class="format-option-label">${format.resolution}</div>
            <div class="format-option-size">${format.ext}${format.filesize ? ' • ' + formatFilesize(format.filesize) : ''}</div>
        `;
        div.addEventListener('click', () => selectFormat(div, format.format_id));
        formatGrid.appendChild(div);
    });

    if (audioFormat && !unique.find(f => f.format_id === audioFormat.format_id)) {
        const div = document.createElement('div');
        div.className = 'format-option';
        div.dataset.formatId = audioFormat.format_id;
        div.innerHTML = `
            <div class="format-option-label">Audio Only</div>
            <div class="format-option-size">${audioFormat.ext}</div>
        `;
        div.addEventListener('click', () => selectFormat(div, audioFormat.format_id));
        formatGrid.appendChild(div);
    }

    selectedFormatId = unique[0]?.format_id || formats[0]?.format_id;
}

function selectFormat(element, formatId) {
    document.querySelectorAll('.format-option').forEach(el => el.classList.remove('selected'));
    element.classList.add('selected');
    selectedFormatId = formatId;
}

async function addToQueue() {
    if (!currentVideoInfo || !selectedFormatId) return;

    const taskId = await invoke('generate_task_id');

    const task = {
        id: taskId,
        url: urlInput.value.trim(),
        title: currentVideoInfo.title,
        thumbnail: currentVideoInfo.thumbnail,
        formatId: selectedFormatId,
        status: 'pending',
        progress: 0,
        speed: '',
        eta: ''
    };

    downloads.unshift(task);
    renderDownloadItem(task);
    updateEmptyState();

    // Start download
    startDownload(task);

    // Clear input
    urlInput.value = '';
    previewEmpty.classList.remove('hidden');
    previewContent.classList.add('hidden');
    currentVideoInfo = null;
}

async function startDownload(task) {
    task.status = 'downloading';
    updateDownloadItem(task);

    try {
        await invoke('download_video', {
            url: task.url,
            formatId: task.formatId,
            outputDir: settings.downloadPath,
            taskId: task.id
        });
        task.status = 'completed';
        task.progress = 100;
    } catch (e) {
        task.status = 'error';
        task.error = e;
    }

    updateDownloadItem(task);
}

function renderDownloadItem(task) {
    const existing = document.getElementById('task-' + task.id);
    if (existing) existing.remove();

    const div = document.createElement('div');
    div.className = 'download-item';
    div.id = 'task-' + task.id;
    div.innerHTML = createDownloadItemHTML(task);
    downloadsList.prepend(div);
}

function createDownloadItemHTML(task) {
    return `
        <div class="download-item-header">
            <div class="download-thumbnail">
                <img src="${task.thumbnail}" alt="">
            </div>
            <div class="download-info">
                <div class="download-title">${task.title}</div>
                <div class="download-format">${task.format || 'Video'}</div>
            </div>
        </div>
        <div class="download-progress-container">
            <div class="progress-bar">
                <div class="progress-fill" style="width: ${task.progress}%"></div>
            </div>
        </div>
        <div class="download-status">
            <span class="status-text">
                <span class="status-dot ${task.status}"></span>
                ${task.status === 'downloading' ? `${task.progress.toFixed(1)}% • ${task.speed}` : task.status}
            </span>
            ${task.status === 'downloading' ? `<span>ETA: ${task.eta}</span>` : ''}
        </div>
    `;
}

function updateDownloadItem(task) {
    const div = document.getElementById('task-' + task.id);
    if (div) {
        div.innerHTML = createDownloadItemHTML(task);
    }
}

function updateEmptyState() {
    if (downloads.length === 0) {
        emptyState.classList.remove('hidden');
    } else {
        emptyState.classList.add('hidden');
    }
}

async function startDownloadListener() {
    await listen('download-progress', (event) => {
        const { task_id, progress, speed, eta, status } = event.payload;
        const task = downloads.find(t => t.id === task_id);
        if (task) {
            task.progress = progress;
            task.speed = speed;
            task.eta = eta;
            task.status = status;
            updateDownloadItem(task);
        }
    });
}

function setLoading(btn, loading) {
    const text = btn.querySelector('.btn-text');
    const loader = btn.querySelector('.btn-loader');

    if (loading) {
        btn.disabled = true;
        text.classList.add('hidden');
        loader.classList.remove('hidden');
    } else {
        btn.disabled = false;
        text.classList.remove('hidden');
        loader.classList.add('hidden');
    }
}

function openSettings() {
    settingsModal.classList.remove('hidden');
}

function closeSettings() {
    settingsModal.classList.add('hidden');
}

function formatDuration(seconds) {
    if (!seconds) return '0:00';
    const h = Math.floor(seconds / 3600);
    const m = Math.floor((seconds % 3600) / 60);
    const s = Math.floor(seconds % 60);

    if (h > 0) {
        return `${h}:${m.toString().padStart(2, '0')}:${s.toString().padStart(2, '0')}`;
    }
    return `${m}:${s.toString().padStart(2, '0')}`;
}

function formatFilesize(bytes) {
    if (!bytes) return '';
    const mb = bytes / (1024 * 1024);
    if (mb >= 1024) {
        return (mb / 1024).toFixed(1) + ' GB';
    }
    return mb.toFixed(1) + ' MB';
}
