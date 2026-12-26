(() => {
  "use strict";

  const ICON_PLAY = '<span class="ui-ico ico-play ui-ico-14" aria-hidden="true"></span>';
  const ICON_PAUSE = '<span class="ui-ico ico-pause ui-ico-14" aria-hidden="true"></span>';
  const ICON_REMOVE = '<span class="ui-ico ico-remove ui-ico-13" aria-hidden="true"></span>';

  let musicState = null;
  let lastSeekSeq = null;
  let lastListKey = "";

  function post(payload) {
    if (window.ipc && typeof window.ipc.postMessage === "function") {
      window.ipc.postMessage(JSON.stringify(payload));
    }
  }

  function el(id) {
    return document.getElementById(id);
  }

  function t(key, fallback, vars) {
    if (typeof window.__frameT === "function") {
      return window.__frameT(key, fallback, vars);
    }
    let out = fallback != null ? String(fallback) : key;
    if (vars) {
      out = out.replace(/\{(\w+)\}/g, (m, name) => (
        vars[name] != null ? String(vars[name]) : m
      ));
    }
    return out;
  }

  function fmt(secs) {
    if (!Number.isFinite(secs) || secs <= 0) return "0:00";
    const total = Math.floor(secs);
    const h = Math.floor(total / 3600);
    const m = Math.floor((total % 3600) / 60);
    const s = total % 60;
    const pad = (n) => String(n).padStart(2, "0");
    return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${m}:${pad(s)}`;
  }

  function fmtDuration(secs) {
    if (!Number.isFinite(secs) || secs <= 0) return "";
    return fmt(secs);
  }

  function renderTrackList() {
    const list = el("music-track-list");
    const empty = el("music-empty");
    const count = el("music-queue-count");
    if (!list || !empty) return;
    const tracks = (musicState && musicState.tracks) || [];
    const currentId = musicState ? musicState.currentId : null;
    const playing = Boolean(musicState && musicState.playing);
    if (count) count.textContent = String(tracks.length);
    empty.hidden = tracks.length > 0;
    list.hidden = tracks.length === 0;

    const key = tracks.map((tr) => `${tr.id}:${tr.title}:${tr.artist}:${tr.source}:${tr.durationSecs}`).join("|")
      + `#${currentId || ""}#${playing ? 1 : 0}#${musicState && musicState.language ? musicState.language : ""}`;
    if (key === lastListKey) return;
    lastListKey = key;

    list.replaceChildren();
    for (const track of tracks) {
      const row = document.createElement("div");
      row.className = "music-track" + (track.id === currentId ? " is-current" : "");
      row.dataset.trackId = track.id;

      const playBtn = document.createElement("button");
      playBtn.type = "button";
      playBtn.className = "music-track-play";
      playBtn.dataset.musicPlay = track.id;
      const isThisPlaying = track.id === currentId && playing;
      playBtn.innerHTML = isThisPlaying ? ICON_PAUSE : ICON_PLAY;
      playBtn.title = isThisPlaying
        ? t("music.pause", "Pause")
        : t("music.play", "Play");
      playBtn.setAttribute("aria-label", playBtn.title);
      row.appendChild(playBtn);

      const main = document.createElement("div");
      main.className = "music-track-main";
      main.dataset.musicSelect = track.id;
      const title = document.createElement("div");
      title.className = "music-track-title";
      title.textContent = track.title;
      title.title = track.title;
      const meta = document.createElement("div");
      meta.className = "music-track-meta";
      const source = document.createElement("span");
      source.className = "music-track-source";
      source.textContent = track.source || "URL";
      meta.appendChild(source);
      const artist = document.createElement("span");
      artist.textContent = track.artist || t("music.unknownArtist", "Unknown artist");
      meta.appendChild(artist);
      const dur = document.createElement("span");
      dur.className = "music-track-dur";
      dur.textContent = fmtDuration(track.durationSecs);
      meta.appendChild(dur);
      main.appendChild(title);
      main.appendChild(meta);
      row.appendChild(main);

      const removeBtn = document.createElement("button");
      removeBtn.type = "button";
      removeBtn.className = "music-track-remove";
      removeBtn.dataset.musicRemove = track.id;
      removeBtn.innerHTML = ICON_REMOVE;
      removeBtn.title = t("music.remove", "Remove");
      removeBtn.setAttribute("aria-label", removeBtn.title);
      row.appendChild(removeBtn);

      list.appendChild(row);
    }
  }

  function render() {
    const s = musicState;
    const showToggle = el("music-show-toggle");
    const minToggle = el("music-min-toggle");
    if (showToggle) showToggle.checked = Boolean(s && s.visible);
    if (minToggle) {
      minToggle.checked = Boolean(s && s.minimized);
      minToggle.disabled = !s || !s.visible;
    }

    const loopBtn = el("music-loop-btn");
    if (loopBtn) {
      loopBtn.classList.toggle("is-active", Boolean(s && s.loopEnabled));
      loopBtn.setAttribute("aria-pressed", s && s.loopEnabled ? "true" : "false");
    }

    const importing = Boolean(s && s.importing);
    const addBtn = el("btn-music-add");
    const urlInput = el("music-url-input");
    if (addBtn) {
      addBtn.disabled = importing;
      addBtn.textContent = importing
        ? t("music.importingShort", "Importing…")
        : t("music.import", "Add to Library");
    }
    if (urlInput) urlInput.disabled = importing;

    const status = el("music-status");
    if (status) {
      if (s && s.status && s.status.message) {
        status.hidden = false;
        status.dataset.kind = s.status.kind || "info";
        status.textContent = s.status.message;
      } else {
        status.hidden = true;
        status.textContent = "";
      }
    }

    const nowPlaying = el("music-now-playing");
    const tracks = (s && s.tracks) || [];
    const current = s && s.currentId ? tracks.find((tr) => tr.id === s.currentId) : null;
    if (nowPlaying) {
      nowPlaying.hidden = !current;
      if (current) {
        const dot = el("music-now-dot");
        if (dot) dot.classList.toggle("is-paused", !s.playing);
        const title = el("music-now-title");
        if (title) title.textContent = current.title;
        const time = el("music-now-time");
        if (time) time.textContent = `${fmt(s.position)} / ${fmt(s.duration > 0 ? s.duration : current.durationSecs)}`;
        const label = el("music-now-label");
        if (label) {
          label.textContent = s.playing
            ? t("music.nowPlaying", "Now playing")
            : t("music.paused", "Paused");
        }
      }
    }

    renderTrackList();
  }

  window.__frameReceiveMusicState = function (state) {
    if (!state || typeof state !== "object") return;
    if (lastSeekSeq === null) lastSeekSeq = state.seekSeq;
    musicState = state;
    render();
  };

  window.__frameMusicTabOpened = function () {
    post({ cmd: "musicReady" });
  };

  function wire() {
    const addBtn = el("btn-music-add");
    const urlInput = el("music-url-input");
    const submitUrl = () => {
      if (!urlInput) return;
      const url = urlInput.value.trim();
      if (!url) {
        if (urlInput.focus) urlInput.focus();
        return;
      }
      post({ cmd: "addMusicTrack", url });
    };
    if (addBtn) addBtn.addEventListener("click", submitUrl);
    if (urlInput) {
      urlInput.addEventListener("keydown", (e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          submitUrl();
        }
      });
    }

    const showToggle = el("music-show-toggle");
    if (showToggle) {
      showToggle.addEventListener("change", () => {
        post({ cmd: "musicSetVisible", visible: showToggle.checked });
      });
    }
    const minToggle = el("music-min-toggle");
    if (minToggle) {
      minToggle.addEventListener("change", () => {
        post({ cmd: "musicSetMinimized", minimized: minToggle.checked });
      });
    }
    const loopBtn = el("music-loop-btn");
    if (loopBtn) {
      loopBtn.addEventListener("click", () => {
        const next = !(musicState && musicState.loopEnabled);
        post({ cmd: "musicSetLoop", enabled: next });
      });
    }

    const list = el("music-track-list");
    if (list) {
      list.addEventListener("click", (e) => {
        const playBtn = e.target.closest("[data-music-play]");
        if (playBtn) {
          const id = playBtn.dataset.musicPlay;
          if (musicState && musicState.currentId === id) {
            post({ cmd: "musicTogglePlay" });
          } else {
            post({ cmd: "musicPlayTrack", id });
          }
          return;
        }
        const removeBtn = e.target.closest("[data-music-remove]");
        if (removeBtn) {
          post({ cmd: "removeMusicTrack", id: removeBtn.dataset.musicRemove });
          return;
        }
        const select = e.target.closest("[data-music-select]");
        if (select) {
          post({ cmd: "musicPlayTrack", id: select.dataset.musicSelect });
        }
      });
    }
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => {
      wire();
      render();
      post({ cmd: "musicReady" });
    });
  } else {
    wire();
    render();
    post({ cmd: "musicReady" });
  }
})();
