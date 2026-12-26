(() => {
  "use strict";

  const audio = new Audio();
  audio.preload = "metadata";
  let state = null;
  let loadedId = null;
  let lastSeekSeq = null;
  let draggingProgress = false;
  let draggingVolume = false;
  let translations = {};
  let translationsLang = null;
  let playlistOpen = false;
  let pendingPlay = false;
  let lastRuntimeSent = 0;

  function post(payload) {
    if (window.ipc && typeof window.ipc.postMessage === "function") {
      window.ipc.postMessage(JSON.stringify(payload));
    }
  }

  function $(id) {
    return document.getElementById(id);
  }

  function tr(key, fallback) {
    const value = translations && typeof translations[key] === "string" ? translations[key] : "";
    return value || fallback;
  }

  function applyTranslations() {
    for (const el of document.querySelectorAll("[data-mp-i18n]")) {
      el.textContent = tr(el.dataset.mpI18n, el.textContent);
    }
    for (const el of document.querySelectorAll("[data-mp-i18n-title]")) {
      const label = tr(el.dataset.mpI18nTitle, el.getAttribute("aria-label") || el.title || "");
      if (label) {
        el.title = label;
        el.setAttribute("aria-label", label);
      }
    }
    for (const el of document.querySelectorAll("[data-mp-i18n-aria]")) {
      const label = tr(el.dataset.mpI18nAria, el.getAttribute("aria-label") || "");
      if (label) el.setAttribute("aria-label", label);
    }
  }

  function loadLanguage(lang) {
    const next = lang || "en";
    if (next === translationsLang) return;
    translationsLang = next;
    document.documentElement.lang = next;
    if (next === "en") {
      translations = {};
      applyTranslations();
      refreshLocalizedUi();
      return;
    }
    fetch(`i18n/${encodeURIComponent(next)}.json`)
      .then((res) => (res.ok ? res.json() : {}))
      .then((data) => {
        if (translationsLang !== next) return;
        translations = data && typeof data === "object" ? data : {};
        applyTranslations();
        refreshLocalizedUi();
      })
      .catch(() => {
        if (translationsLang !== next) return;
        translations = {};
        applyTranslations();
        refreshLocalizedUi();
      });
  }

  function refreshLocalizedUi() {
    renderMeta();
    renderPlaylist();
    updatePlayButton(Boolean(state && state.playing));
  }

  function clamp01(v) {
    return Math.max(0, Math.min(1, Number(v) || 0));
  }

  function fmt(secs) {
    if (!Number.isFinite(secs) || secs < 0) secs = 0;
    const total = Math.floor(secs);
    const h = Math.floor(total / 3600);
    const m = Math.floor((total % 3600) / 60);
    const s = total % 60;
    const pad = (n) => String(n).padStart(2, "0");
    return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${m}:${pad(s)}`;
  }

  function setRangeFill(input) {
    const min = Number(input.min || 0);
    const max = Number(input.max || 100);
    const pct = max > min ? ((Number(input.value) - min) / (max - min)) * 100 : 0;
    input.style.setProperty("--fill", `${Math.max(0, Math.min(100, pct))}%`);
  }

  function setVolumeUi(volume) {
    const pct = Math.round(clamp01(volume) * 100);
    for (const input of [$("mp-volume"), $("mp-volume-inline")]) {
      if (!input) continue;
      if (!draggingVolume) input.value = String(pct);
      setRangeFill(input);
    }
  }

  function currentDuration() {
    if (state && Number(state.duration) > 0) return Number(state.duration);
    const track = currentTrack();
    if (track && Number(track.durationSecs) > 0) return Number(track.durationSecs);
    return Number.isFinite(audio.duration) && audio.duration > 0 ? audio.duration : 0;
  }

  function updateProgressUi(position, duration) {
    const dur = duration > 0 ? duration : 0;
    const pos = Math.max(0, Math.min(dur > 0 ? dur : 0, position || 0));
    const range = $("mp-progress-range");
    if (range && !draggingProgress) {
      range.value = dur > 0 ? String(Math.round((pos / dur) * 1000)) : "0";
      setRangeFill(range);
    }
    const elapsed = $("mp-elapsed");
    const total = $("mp-duration");
    if (elapsed) elapsed.textContent = fmt(pos);
    if (total) total.textContent = fmt(dur);
  }

  function updatePlayButton(playing) {
    const icon = $("mp-play-icon");
    const btn = $("mp-play");
    if (icon) {
      icon.classList.toggle("ico-pause", Boolean(playing));
      icon.classList.toggle("ico-play", !playing);
    }
    if (btn) {
      btn.title = playing
        ? tr("music.pause", "Pause")
        : tr("music.play", "Play");
      btn.setAttribute("aria-label", btn.title);
    }
    const art = $("mp-art");
    if (art) art.classList.toggle("is-playing", Boolean(playing));
  }

  function currentTrack() {
    if (!state || !state.currentId) return null;
    return (state.tracks || []).find((t) => t.id === state.currentId) || null;
  }

  function renderMeta() {
    const track = currentTrack();
    const title = $("mp-title");
    const artist = $("mp-artist");
    const source = $("mp-source");
    const playBtn = $("mp-play");
    if (title) {
      title.textContent = track ? track.title : tr("music.noTrackSelected", "No track selected");
    }
    if (artist) {
      artist.textContent = track
        ? (track.artist || tr("music.unknownArtist", "Unknown artist"))
        : tr("music.emptyHint", "Add a music URL to get started");
    }
    if (source) {
      source.hidden = !track || !track.source;
      source.textContent = track ? track.source : "";
    }
    if (playBtn) {
      const hasTracks = Boolean(state && (state.tracks || []).length > 0);
      playBtn.disabled = !hasTracks;
    }
    const loopBtn = $("mp-loop");
    if (loopBtn) loopBtn.classList.toggle("is-active", Boolean(state && state.loopEnabled));
    const minBtn = $("mp-minimize");
    if (minBtn) {
      minBtn.title = tr("music.compactMode", "Compact mode");
      minBtn.setAttribute("aria-label", minBtn.title);
    }
  }

  function renderPlaylist() {
    const panel = $("mp-playlist-panel");
    const list = $("mp-playlist-list");
    const btn = $("mp-playlist-btn");
    const count = $("mp-playlist-count");
    const tracks = (state && state.tracks) || [];
    const open = playlistOpen && !(state && state.minimized);
    if (panel) panel.hidden = !open;
    if (btn) {
      btn.classList.toggle("is-active", open);
      btn.setAttribute("aria-expanded", open ? "true" : "false");
    }
    if (count) count.textContent = String(tracks.length);
    if (!list) return;

    list.textContent = "";
    if (tracks.length === 0) {
      const empty = document.createElement("div");
      empty.className = "mp-playlist-empty";
      empty.textContent = tr("music.playlistEmpty", "Playlist is empty");
      list.appendChild(empty);
      return;
    }
    const currentId = state && state.currentId;
    for (const track of tracks) {
      const item = document.createElement("button");
      item.type = "button";
      item.className = "mp-playlist-item" + (track.id === currentId ? " is-current" : "");
      item.dataset.trackId = track.id;
      item.title = track.title;
      const meta = document.createElement("span");
      meta.className = "mp-playlist-item-meta";
      const title = document.createElement("span");
      title.className = "mp-playlist-item-title";
      title.textContent = track.title;
      const artist = document.createElement("span");
      artist.className = "mp-playlist-item-artist";
      artist.textContent = track.artist || tr("music.unknownArtist", "Unknown artist");
      meta.appendChild(title);
      meta.appendChild(artist);
      item.appendChild(meta);
      if (track.id === currentId) {
        const badge = document.createElement("span");
        badge.className = "mp-playlist-item-badge";
        badge.textContent = state && state.playing ? "▶" : "Ⅱ";
        item.appendChild(badge);
      }
      list.appendChild(item);
    }
  }

  function loadTrack(id, startPlaying) {
    loadedId = id;
    if (!id) {
      audio.pause();
      audio.removeAttribute("src");
      audio.load();
      return;
    }
    audio.src = `music/${encodeURIComponent(id)}`;
    audio.load();
    if (startPlaying) {
      pendingPlay = true;
      audio.play().then(() => {
        pendingPlay = false;
      }).catch(() => {
        pendingPlay = false;
      });
    }
  }

  function sendRuntime(force) {
    if (loadedId === null) return;
    const now = Date.now();
    if (!force && now - lastRuntimeSent < 450) return;
    lastRuntimeSent = now;
    post({
      cmd: "musicRuntime",
      current_id: loadedId,
      playing: !audio.paused && !audio.ended,
      position: Number.isFinite(audio.currentTime) ? audio.currentTime : 0,
      duration: Number.isFinite(audio.duration) && audio.duration > 0 ? audio.duration : 0,
    });
  }

  window.__playerState = function (next) {
    if (!next || typeof next !== "object") return;
    state = next;
    loadLanguage(state.language);
    document.body.classList.toggle("is-minimized", Boolean(state.minimized));
    if (state.minimized) playlistOpen = false;
    renderMeta();
    renderPlaylist();
    setVolumeUi(state.volume);
    if (!draggingVolume) audio.volume = clamp01(state.volume);

    const targetId = state.currentId || null;
    if (targetId !== loadedId) {
      loadTrack(targetId, Boolean(state.playing));
    } else if (targetId) {
      if (state.playing && audio.paused) {
        audio.play().catch(() => {});
      } else if (!state.playing && !audio.paused) {
        audio.pause();
      }
    }
    if (lastSeekSeq === null) {
      lastSeekSeq = state.seekSeq;
    } else if (state.seekSeq !== lastSeekSeq) {
      lastSeekSeq = state.seekSeq;
      const target = Math.max(0, Number(state.seekPosition) || 0);
      if (Number.isFinite(audio.duration) && audio.duration > 0) {
        audio.currentTime = Math.min(target, audio.duration);
      } else {
        const applySeek = () => {
          audio.removeEventListener("loadedmetadata", applySeek);
          if (Number.isFinite(audio.duration) && audio.duration > 0) {
            audio.currentTime = Math.min(target, audio.duration);
          }
        };
        audio.addEventListener("loadedmetadata", applySeek);
      }
    }
    if (!draggingProgress) {
      updateProgressUi(state.position, currentDuration());
    }
    updatePlayButton(Boolean(state.playing));
  };

  $("mp-play").addEventListener("click", () => post({ cmd: "musicTogglePlay" }));
  $("mp-prev").addEventListener("click", () => post({ cmd: "musicPrev" }));
  $("mp-next").addEventListener("click", () => post({ cmd: "musicNext" }));
  $("mp-minimize").addEventListener("click", () => {
    post({ cmd: "musicSetMinimized", minimized: true });
  });
  $("mp-restore").addEventListener("click", () => {
    post({ cmd: "musicSetMinimized", minimized: false });
  });
  $("mp-hide").addEventListener("click", () => post({ cmd: "musicSetVisible", visible: false }));
  $("mp-loop").addEventListener("click", () => {
    post({ cmd: "musicSetLoop", enabled: !(state && state.loopEnabled) });
  });
  $("mp-playlist-btn").addEventListener("click", () => {
    playlistOpen = !playlistOpen;
    renderPlaylist();
  });
  $("mp-playlist-close").addEventListener("click", () => {
    playlistOpen = false;
    renderPlaylist();
  });
  $("mp-playlist-list").addEventListener("click", (e) => {
    const item = e.target.closest("[data-track-id]");
    if (!item) return;
    post({ cmd: "musicPlayTrack", id: item.dataset.trackId });
  });

  const progress = $("mp-progress-range");
  progress.addEventListener("pointerdown", () => { draggingProgress = true; });
  progress.addEventListener("input", () => {
    setRangeFill(progress);
    const dur = currentDuration();
    if (dur > 0) updateProgressUi((Number(progress.value) / 1000) * dur, dur);
  });
  const commitSeek = () => {
    draggingProgress = false;
    const dur = currentDuration();
    if (dur > 0) {
      const pos = (Number(progress.value) / 1000) * dur;
      post({ cmd: "musicSeek", position: pos });
    }
  };
  progress.addEventListener("change", commitSeek);
  progress.addEventListener("pointerup", commitSeek);

  for (const id of ["mp-volume", "mp-volume-inline"]) {
    const input = $(id);
    if (!input) continue;
    input.addEventListener("pointerdown", () => { draggingVolume = true; });
    input.addEventListener("input", () => {
      const v = clamp01(Number(input.value) / 100);
      audio.volume = v;
      for (const other of [$("mp-volume"), $("mp-volume-inline")]) {
        if (!other) continue;
        other.value = input.value;
        setRangeFill(other);
      }
    });
    input.addEventListener("change", () => {
      draggingVolume = false;
      const v = clamp01(Number(input.value) / 100);
      post({ cmd: "musicSetVolume", volume: v });
    });
  }

  audio.addEventListener("loadedmetadata", () => {
    if (pendingPlay) {
      pendingPlay = false;
      audio.play().catch(() => {});
    }
    if (state) updateProgressUi(audio.currentTime, audio.duration || state.duration);
    sendRuntime(true);
  });
  audio.addEventListener("play", () => {
    updatePlayButton(true);
    sendRuntime(true);
  });
  audio.addEventListener("pause", () => {
    if (!audio.ended) updatePlayButton(false);
    sendRuntime(true);
  });
  audio.addEventListener("seeked", () => sendRuntime(true));
  audio.addEventListener("timeupdate", () => {
    if (!draggingProgress) {
      updateProgressUi(audio.currentTime, currentDuration());
    }
    sendRuntime(false);
  });
  audio.addEventListener("ended", () => {
    if (state && state.loopEnabled) {
      audio.currentTime = 0;
      audio.play().catch(() => {});
      sendRuntime(true);
    } else {
      post({ cmd: "musicNext" });
    }
  });
  audio.addEventListener("error", () => {
    sendRuntime(true);
  });

  window.addEventListener("keydown", (e) => {
    if (e.code === "Escape" && playlistOpen) {
      playlistOpen = false;
      renderPlaylist();
      return;
    }
    if (e.code === "Space") {
      e.preventDefault();
      post({ cmd: "musicTogglePlay" });
    } else if (e.code === "ArrowRight" && e.shiftKey) {
      post({ cmd: "musicNext" });
    } else if (e.code === "ArrowLeft" && e.shiftKey) {
      post({ cmd: "musicPrev" });
    }
  });

  applyTranslations();
  renderPlaylist();
  post({ cmd: "musicReady" });
})();
