// ---------- A small playable piano, with the same keys as the app ----------
(() => {
  const piano = document.getElementById("piano");
  if (!piano) return;
  const NAMES = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];
  const noteEl = document.getElementById("play-note");
  const octaveEl = document.getElementById("play-octave");
  const keys = new Map([...piano.querySelectorAll(".key")].map((k) => [k.dataset.key, k]));
  let octave = 4;
  let ctx = null, out = null;
  const voices = new Map();

  function audio() {
    if (ctx) return ctx;
    ctx = new (window.AudioContext || window.webkitAudioContext)();
    const master = ctx.createGain();
    master.gain.value = 0.32;
    const comp = ctx.createDynamicsCompressor();
    // A short echo gives the notes some room.
    const delay = ctx.createDelay(1);
    delay.delayTime.value = 0.27;
    const feedback = ctx.createGain();
    feedback.gain.value = 0.28;
    const wet = ctx.createGain();
    wet.gain.value = 0.22;
    out = ctx.createGain();
    out.connect(master);
    out.connect(delay);
    delay.connect(feedback).connect(delay);
    delay.connect(wet).connect(master);
    master.connect(comp).connect(ctx.destination);
    return ctx;
  }

  function on(note) {
    if (voices.has(note)) return;
    const ac = audio();
    if (ac.state === "suspended") ac.resume();
    const midi = 12 * (octave + 1) + note;
    const f = 440 * Math.pow(2, (midi - 69) / 12);
    const t = ac.currentTime;
    const env = ac.createGain();
    env.gain.setValueAtTime(0, t);
    env.gain.linearRampToValueAtTime(0.9, t + 0.006);
    env.gain.exponentialRampToValueAtTime(0.35, t + 0.5);
    const filter = ac.createBiquadFilter();
    filter.type = "lowpass";
    filter.frequency.setValueAtTime(Math.min(9000, f * 9), t);
    filter.frequency.exponentialRampToValueAtTime(Math.min(4000, f * 3), t + 0.6);
    const a = ac.createOscillator();
    a.type = "triangle";
    a.frequency.value = f;
    const b = ac.createOscillator();
    b.type = "sine";
    b.frequency.value = f * 2;
    b.detune.value = 4;
    const bGain = ac.createGain();
    bGain.gain.value = 0.25;
    a.connect(filter);
    b.connect(bGain).connect(filter);
    filter.connect(env).connect(out);
    a.start(t);
    b.start(t);
    voices.set(note, { env, oscs: [a, b] });
    piano.querySelector(`[data-note="${note}"]`)?.classList.add("on");
    noteEl.textContent = NAMES[midi % 12] + (Math.floor(midi / 12) - 1);
  }

  function off(note) {
    const v = voices.get(note);
    if (!v) return;
    voices.delete(note);
    const t = ctx.currentTime;
    v.env.gain.cancelScheduledValues(t);
    v.env.gain.setValueAtTime(Math.max(v.env.gain.value, 0.0001), t);
    v.env.gain.exponentialRampToValueAtTime(0.0001, t + 0.35);
    v.oscs.forEach((o) => o.stop(t + 0.4));
    piano.querySelector(`[data-note="${note}"]`)?.classList.remove("on");
  }

  const allOff = () => [...voices.keys()].forEach(off);
  const setOctave = (o) => {
    allOff();
    octave = Math.max(1, Math.min(7, o));
    octaveEl.textContent = `Octave ${octave}`;
  };

  // Computer keyboard, the same letters as in the app.
  const typing = (e) => e.target.closest?.("input, textarea, select, [contenteditable]");
  window.addEventListener("keydown", (e) => {
    if (e.repeat || e.ctrlKey || e.metaKey || e.altKey || typing(e)) return;
    const k = e.key.toLowerCase();
    if (k === "z") { setOctave(octave - 1); e.preventDefault(); return; }
    if (k === "x") { setOctave(octave + 1); e.preventDefault(); return; }
    const key = keys.get(k);
    if (!key) return;
    e.preventDefault();
    on(Number(key.dataset.note));
  });
  window.addEventListener("keyup", (e) => {
    const key = keys.get(e.key.toLowerCase());
    if (key) off(Number(key.dataset.note));
  });
  window.addEventListener("blur", allOff);

  // Mouse and touch, including sliding a finger across the keys.
  const pointers = new Map();
  const press = (pid, key) => {
    const prev = pointers.get(pid);
    if (prev === key) return;
    if (prev) off(Number(prev.dataset.note));
    pointers.set(pid, key);
    if (key) on(Number(key.dataset.note));
  };
  const release = (e) => {
    const prev = pointers.get(e.pointerId);
    if (prev) off(Number(prev.dataset.note));
    pointers.delete(e.pointerId);
  };
  piano.addEventListener("pointerdown", (e) => {
    const key = e.target.closest(".key");
    if (!key) return;
    e.preventDefault();
    try { piano.setPointerCapture(e.pointerId); } catch {}
    press(e.pointerId, key);
  });
  piano.addEventListener("pointermove", (e) => {
    if (!pointers.has(e.pointerId)) return;
    const key = document.elementFromPoint(e.clientX, e.clientY)?.closest(".key") || null;
    press(e.pointerId, key);
  });
  ["pointerup", "pointercancel", "lostpointercapture"].forEach((t) => piano.addEventListener(t, release));
  // Keyboard users: Enter or Space on a focused key plays it.
  piano.addEventListener("click", (e) => {
    const key = e.target.closest(".key");
    if (!key || e.detail !== 0) return;
    const n = Number(key.dataset.note);
    on(n);
    setTimeout(() => off(n), 300);
  });
})();

// ---------- Downloads: link straight to the files of the latest release ----------
(() => {
  const ua = navigator.userAgent;
  const platform = (navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || "";
  let os = null;
  if (/Win/i.test(platform) || /Windows/i.test(ua)) os = "windows";
  else if (/Mac/i.test(platform) && !/iPhone|iPad/i.test(ua)) os = "mac";
  else if (/Linux/i.test(platform) && !/Android/i.test(ua)) os = "linux";

  const names = { windows: "Windows", mac: "macOS", linux: "Linux" };
  const heroBtn = document.getElementById("hero-dl");
  const heroLabel = heroBtn.querySelector(".button-label");
  const heroSub = document.getElementById("hero-dl-sub");
  if (os) {
    heroLabel.textContent = `Download for ${names[os]}`;
    const row = document.querySelector(`.downloads li[data-os="${os === "mac" ? "mac-arm" : os}"]`);
    row && row.classList.add("mine");
    if (os === "mac") document.querySelector('.downloads li[data-os="mac-intel"]').classList.add("mine");
  }

  const match = {
    windows: (n) => /\.exe$/i.test(n),
    "mac-arm": (n) => /aarch64.*\.dmg$/i.test(n),
    "mac-intel": (n) => /x86_64.*\.dmg$/i.test(n),
    linux: (n) => /\.appimage$/i.test(n),
    deb: (n) => /\.deb$/i.test(n),
  };
  const mb = (bytes) => `${Math.max(1, Math.round(bytes / 1048576))} MB`;

  fetch("https://api.github.com/repos/matthias-peterlini/Oxbeat/releases/latest", {
    headers: { Accept: "application/vnd.github+json" },
  })
    .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
    .then((rel) => {
      const version = String(rel.tag_name || "").replace(/^v/, "");
      if (version) {
        document.getElementById("dl-version").textContent = version;
        document.getElementById("meta-version").textContent = version;
      }
      const found = {};
      document.querySelectorAll(".downloads li").forEach((li) => {
        const asset = (rel.assets || []).find((a) => match[li.dataset.os](a.name));
        if (!asset) return;
        found[li.dataset.os] = asset;
        const a = li.querySelector(".dl-get");
        a.href = asset.browser_download_url;
        a.querySelector(".dl-size").textContent = mb(asset.size);
        a.setAttribute("aria-label", `Download ${asset.name}, ${mb(asset.size)}`);
      });
      // On Windows there's only one file, so the big button can fetch it directly.
      if (os === "windows" && found.windows) {
        heroBtn.href = found.windows.browser_download_url;
        heroSub.textContent = `Version ${version} · ${mb(found.windows.size)}`;
      } else if (version) {
        heroSub.textContent = `Version ${version} · free, no account`;
      }
    })
    .catch(() => {});
})();

// ---------- A drum machine with the app's grooves ----------
(() => {
  const gridEl = document.getElementById("beat-grid");
  if (!gridEl) return;
  // The same patterns as Oxbeat's loop library (src/music/loops.rs):
  // x accent, o normal, - ghost, . rest.
  const STYLES = {
    "Pop":       { bpm: 110, swing: 0,    kick: "x.......x.x.....", snare: "....x.......x...", hat: "o.o.o.o.o.o.o.o.", open: "................" },
    "Hip-Hop":   { bpm: 90,  swing: 0.45, kick: "x......o..x.....", snare: "....x.......x...", hat: "o.o.o.o.o.o.o.oo", open: "..............o." },
    "Trap":      { bpm: 140, swing: 0,    kick: "x......x..x...x.", snare: "........x.......", hat: "ooooo.o.ooooo.oo", open: "......o........." },
    "Lo-fi":     { bpm: 78,  swing: 0.6,  kick: "x.......x.o.....", snare: "....o.......o..-", hat: "o.ooo.ooo.ooo.oo", open: "................" },
    "House":     { bpm: 124, swing: 0,    kick: "x...x...x...x...", snare: "....x.......x...", hat: "-.o--.o--.o--.o-", open: "..o...o...o...o." },
    "Funk":      { bpm: 104, swing: 0.25, kick: "x..x..x...x..x..", snare: "....x..-.-..x..-", hat: "oooooooooooooooo", open: "..............o." },
    "Reggaeton": { bpm: 95,  swing: 0,    kick: "x...x...x...x...", snare: "...x..x....x..x.", hat: "o.o.o.o.o.o.o.o.", open: "................" },
  };
  const LANES = [["kick", "Kick"], ["snare", "Snare"], ["hat", "Hi-hat"], ["open", "Open hat"]];
  const VEL = { x: 1, o: 0.75, "-": 0.4 };
  const steps = {};
  const cells = {};
  let style = "Pop", bpm = 110, swing = 0;

  // Build the grid once.
  for (const [lane, label] of LANES) {
    const name = document.createElement("div");
    name.className = "lane";
    name.textContent = label;
    gridEl.append(name);
    cells[lane] = [];
    for (let i = 0; i < 16; i++) {
      const b = document.createElement("button");
      b.className = "step" + (i % 4 === 0 ? " beat-start" : "");
      b.setAttribute("aria-label", `${label}, step ${i + 1}`);
      b.addEventListener("click", () => {
        steps[lane][i] = steps[lane][i] ? 0 : 1;
        paint(lane, i);
        if (steps[lane][i]) hit(lane, steps[lane][i], audio().currentTime);
      });
      gridEl.append(b);
      cells[lane].push(b);
    }
  }
  function paint(lane, i) {
    const v = steps[lane][i];
    const c = cells[lane][i];
    c.classList.toggle("on", v > 0);
    c.classList.toggle("soft", v > 0 && v < 0.6);
    c.setAttribute("aria-pressed", v > 0 ? "true" : "false");
  }
  function load(name) {
    const s = STYLES[name];
    style = name; swing = s.swing; setTempo(s.bpm);
    for (const [lane] of LANES) {
      steps[lane] = [...s[lane]].map((ch) => VEL[ch] || 0);
      for (let i = 0; i < 16; i++) paint(lane, i);
    }
    stylesEl.querySelectorAll("button").forEach((b) => b.setAttribute("aria-pressed", b.textContent === name ? "true" : "false"));
  }

  const stylesEl = document.getElementById("beat-styles");
  for (const name of Object.keys(STYLES)) {
    const b = document.createElement("button");
    b.textContent = name;
    b.addEventListener("click", () => load(name));
    stylesEl.append(b);
  }
  const tempoEl = document.getElementById("beat-tempo");
  const bpmEl = document.getElementById("beat-bpm");
  function setTempo(v) { bpm = Number(v); tempoEl.value = bpm; bpmEl.textContent = bpm; }
  tempoEl.addEventListener("input", () => setTempo(tempoEl.value));

  // ---- Sound: small synthesized kit, like the app's built-in Studio Kit ----
  let ac = null, out = null, noise = null;
  function audio() {
    if (ac) return ac;
    ac = new (window.AudioContext || window.webkitAudioContext)();
    out = ac.createDynamicsCompressor();
    const g = ac.createGain();
    g.gain.value = 0.8;
    out.connect(g).connect(ac.destination);
    noise = ac.createBuffer(1, ac.sampleRate, ac.sampleRate);
    const d = noise.getChannelData(0);
    for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
    return ac;
  }
  function env(t, peak, decay) {
    const g = ac.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.exponentialRampToValueAtTime(peak, t + 0.002);
    g.gain.exponentialRampToValueAtTime(0.0001, t + decay);
    g.connect(out);
    return g;
  }
  function noiseHit(t, peak, decay, type, freq) {
    const src = ac.createBufferSource();
    src.buffer = noise;
    const f = ac.createBiquadFilter();
    f.type = type; f.frequency.value = freq;
    src.connect(f).connect(env(t, peak, decay));
    src.start(t); src.stop(t + decay + 0.05);
  }
  function hit(lane, v, t) {
    if (lane === "kick") {
      const o = ac.createOscillator();
      o.frequency.setValueAtTime(150, t);
      o.frequency.exponentialRampToValueAtTime(45, t + 0.12);
      o.connect(env(t, 0.9 * v, 0.35));
      o.start(t); o.stop(t + 0.4);
    } else if (lane === "snare") {
      const o = ac.createOscillator();
      o.type = "triangle";
      o.frequency.setValueAtTime(220, t);
      o.connect(env(t, 0.25 * v, 0.1));
      o.start(t); o.stop(t + 0.15);
      noiseHit(t, 0.5 * v, 0.18, "highpass", 1200);
    } else if (lane === "hat") {
      noiseHit(t, 0.22 * v, 0.045, "highpass", 7000);
    } else {
      noiseHit(t, 0.2 * v, 0.3, "highpass", 6000);
    }
  }

  // ---- Clock: schedule a little ahead so timing stays tight ----
  const playBtn = document.getElementById("beat-play");
  let timer = null, next = 0, step = 0, lit = -1;
  const queue = [];
  function schedule() {
    const sixteenth = 60 / bpm / 4;
    while (next < ac.currentTime + 0.12) {
      const late = step % 2 === 1 ? swing * sixteenth / 3 : 0;
      for (const [lane] of LANES) {
        const v = steps[lane][step];
        // Open hat chokes the closed one, as on a real kit.
        if (v && !(lane === "hat" && steps.open[step])) hit(lane, v, next + late);
      }
      queue.push([step, next + late]);
      next += sixteenth;
      step = (step + 1) % 16;
    }
    while (queue.length && queue[0][1] <= ac.currentTime) {
      const [s] = queue.shift();
      if (lit >= 0) LANES.forEach(([l]) => cells[l][lit].classList.remove("now"));
      LANES.forEach(([l]) => cells[l][s].classList.add("now"));
      lit = s;
    }
  }
  function stop() {
    clearInterval(timer); timer = null;
    if (lit >= 0) LANES.forEach(([l]) => cells[l][lit].classList.remove("now"));
    lit = -1; queue.length = 0;
    playBtn.setAttribute("aria-pressed", "false");
    playBtn.querySelector(".sr").textContent = "Play";
  }
  playBtn.addEventListener("click", () => {
    if (timer) return stop();
    audio();
    if (ac.state === "suspended") ac.resume();
    step = 0; next = ac.currentTime + 0.05;
    timer = setInterval(schedule, 25);
    playBtn.setAttribute("aria-pressed", "true");
    playBtn.querySelector(".sr").textContent = "Stop";
  });
  document.addEventListener("visibilitychange", () => { if (document.hidden && timer) stop(); });

  load(style);
})();
