// The preview page. Sounds come from earcon itself, compiled to WebAssembly.

const $ = (id) => document.getElementById(id);

const GROUPS = {
  Status: ["info", "success", "warning", "error", "danger"],
  Interaction: ["click", "toggle-on", "toggle-off", "open", "close", "select", "delete", "denied"],
};
const OCTAVE = 1200; // cents

let wasm;
let themes = [];
let events = [];
let theme = "soft";
let last = { event: "success", cents: 0 };
let tuning = { pitch: 0, length: 1, brightness: 0 };

// ---- Sound ----

let audio;
let output;
const buffers = new Map();

async function load() {
  const response = await fetch("earcon.wasm");
  if (!response.ok) throw new Error(`earcon.wasm: ${response.status}`);
  const { instance } = await WebAssembly.instantiate(await response.arrayBuffer());
  wasm = instance.exports;
  const length = wasm.list_names();
  const bytes = new Uint8Array(wasm.memory.buffer, wasm.names_start(), length);
  [themes, events] = new TextDecoder().decode(bytes).split("\n").map((line) => line.split(" "));
}

function render(themeName, event, cents) {
  const key = `${themeName} ${event} ${cents}`;
  let buffer = buffers.get(key);
  if (!buffer) {
    const length = wasm.render(themes.indexOf(themeName), events.indexOf(event), cents,
      tuning.pitch, tuning.length, tuning.brightness);
    if (length === 0) return null;
    buffer = audio.createBuffer(1, length, wasm.sample_rate());
    buffer.copyToChannel(new Float32Array(wasm.memory.buffer, wasm.samples_start(), length), 0);
    buffers.set(key, buffer);
  }
  return buffer;
}

function setVolume() {
  // Squared, because loudness is not heard in proportion to amplitude.
  if (output) output.gain.value = ($("volume").value / 100) ** 2 * 1.5;
}

function openAudio() {
  if (!audio) {
    // Browsers only allow this after a click or key press.
    audio = new AudioContext();
    output = audio.createGain();
    output.connect(audio.destination);
    setVolume();
  }
  if (audio.state === "suspended") audio.resume();
}

function playBuffer(buffer, delay = 0) {
  const source = audio.createBufferSource();
  source.buffer = buffer;
  source.connect(output);
  source.start(audio.currentTime + delay);
  return source;
}

/** Plays an event and returns what is playing, or null. */
function sound(event, { cents = 0, inTheme = theme, delay = 0 } = {}) {
  if (!wasm) return null;
  openAudio();
  const buffer = render(inTheme, event, cents);
  return buffer && playBuffer(buffer, delay);
}

// ---- Comparing themes ----

const PAUSE = 0.35; // seconds between themes
let comparison = null;

/** Plays the last sound in every theme, one after the other. */
function compare() {
  if (comparison) return;
  stopOwn();
  const button = $("compare");
  comparison = { sources: [], timers: [] };
  button.setAttribute("aria-disabled", "true");
  let delay = 0;
  for (const inTheme of themes) {
    const source = sound(last.event, { cents: last.cents, inTheme, delay });
    if (!source) continue;
    comparison.sources.push(source);
    comparison.timers.push(setTimeout(() => { button.textContent = `Playing ${inTheme}`; }, delay * 1000));
    delay += source.buffer.duration + PAUSE;
  }
  comparison.timers.push(setTimeout(stopComparing, delay * 1000));
}

function stopComparing() {
  if (!comparison) return;
  comparison.timers.forEach(clearTimeout);
  comparison.sources.forEach((source) => source.stop());
  comparison = null;
  $("compare").setAttribute("aria-disabled", "false");
  $("compare").textContent = "Play it in every theme";
}

/** Plays an event in the current theme and shows its code. */
function play(event, cents = 0) {
  stopComparing();
  stopOwn();
  last = { event, cents };
  sound(event, { cents });
  showCode();
}

// ---- Code ----

const decimal = (number) => (Number.isInteger(number) ? number.toFixed(1) : String(number));
const variant = (event) => event.replace(/(^|-)(.)/g, (_, dash, letter) => letter.toUpperCase());

/** The code for the current theme with the adjustments made to it. */
function themeCode() {
  const changes = [];
  if (tuning.pitch !== 0) changes.push(`transpose(${tuning.pitch.toFixed(1)})`);
  if (tuning.length !== 1) changes.push(`stretch(${decimal(tuning.length)})`);
  if (tuning.brightness !== 0) changes.push(`brighten(${decimal(tuning.brightness)})`);
  return `let theme = ${[`Theme::${theme}()`, ...changes].join("\n    .")};`;
}

function showCode() {
  const event = `Event::${variant(last.event)}`;
  const call = last.cents === 0
    ? `theme.render(${event});`
    : `theme\n    .recipe(${event})\n    .clone()\n    .transpose(${last.cents.toFixed(1)}) // in cents, rising with progress\n    .render();`;
  $("last").textContent = `${event} in ${theme}`;
  $("heard").textContent = event;
  $("snippet").textContent =
    `use earcon::{Event, Theme};\n\n${themeCode()}\nlet sound = ${call}\nlet samples = sound.samples(); // mono, 48 kHz\nlet wav = sound.to_wav();`;
}

async function copy(button, text) {
  const label = button.dataset.label ??= button.textContent;
  try {
    await navigator.clipboard.writeText(text);
    button.textContent = "Copied";
  } catch {
    button.textContent = "Select and copy it instead";
  }
  setTimeout(() => { button.textContent = label; }, 1600);
}

// ---- The pretend app ----

const CAPACITY = 100; // MB
const NEARLY_FULL = 80;
const incoming = [["slides.key", 18], ["budget.xlsx", 4], ["video.mp4", 27], ["photos.zip", 21], ["draft.docx", 3]];

let files = [["report.pdf", 12], ["photo.jpg", 8], ["interview.wav", 24]].map(([name, size]) => ({ name, size }));
let selected = null;
let transfer = null;
let uploads = 0;

const say = (text) => { $("status").textContent = text; };
const used = () => files.reduce((sum, file) => sum + file.size, 0);
const online = () => $("online").checked;
const later = (seconds, action) => setTimeout(action, seconds * 1000);

function nextFile() {
  const [name, size] = incoming[uploads % incoming.length];
  const round = Math.floor(uploads / incoming.length);
  return { name: round ? name.replace(".", ` ${round + 1}.`) : name, size };
}

/** Why an action is not available right now, or null if it is. */
function obstacle(action) {
  if (action !== "delete" && !online()) return "You are offline. Go online in Settings.";
  if (action === "upload") {
    if (transfer) return "Wait for the current upload, or cancel it.";
    if (used() + nextFile().size > CAPACITY) return `There is no room for ${nextFile().name}. Delete a file first.`;
    return null;
  }
  return selected ? null : "Select a file first.";
}

function draw() {
  $("files").replaceChildren(...files.map((file) => {
    const button = document.createElement("button");
    button.type = "button";
    button.setAttribute("aria-pressed", String(file === selected));
    const size = document.createElement("span");
    size.className = "size";
    size.textContent = `${file.size} MB`;
    button.append(file.name, size);
    button.addEventListener("click", () => {
      const index = files.indexOf(file);
      selected = file === selected ? null : file;
      play("select");
      say(selected ? `${file.name} selected.` : "Nothing selected.");
      draw();
      $("files").querySelectorAll("button")[index].focus();
    });
    const item = document.createElement("li");
    item.append(button);
    return item;
  }));
  if (files.length === 0) {
    const item = document.createElement("li");
    item.className = "empty";
    item.textContent = "No files yet. Upload one.";
    $("files").append(item);
  }
  $("storage").value = used();
  $("storage-text").textContent = `${used()} of ${CAPACITY} MB`;
  $("transfer").hidden = !transfer;
  for (const [id, action] of [["upload", "upload"], ["upload-broken", "upload"], ["share", "share"], ["link", "link"], ["delete", "delete"]]) {
    $(id).setAttribute("aria-disabled", String(obstacle(action) !== null));
  }
}

/** Runs an action, or explains why it is not available. */
function attempt(action, run) {
  const reason = obstacle(action);
  if (reason) {
    play("denied");
    say(reason);
  } else {
    run();
  }
}

function upload(broken) {
  const file = nextFile();
  play("start");
  say(`Uploading ${file.name}.`);
  transfer = { file, done: 0 };
  $("transfer-name").textContent = file.name;
  $("progress").value = 0;
  transfer.timer = setInterval(() => {
    transfer.done += 2;
    $("progress").value = transfer.done;
    if (broken && transfer.done >= 64) return endUpload("error", `${file.name} is damaged and could not be uploaded.`);
    if (transfer.done >= 100) {
      const before = used();
      files.push(file);
      uploads += 1;
      endUpload("complete", `${file.name} uploaded.`);
      if (before < NEARLY_FULL && used() >= NEARLY_FULL) {
        later(1.1, () => { play("warning"); say("Storage is almost full."); });
      }
    } else if (transfer.done % 10 === 0) {
      play("select", (transfer.done / 100) * OCTAVE);
    }
  }, 70);
  draw();
}

function stopUpload() {
  clearInterval(transfer?.timer);
  transfer = null;
}

function endUpload(event, message) {
  stopUpload();
  play(event);
  say(message);
  draw();
}

$("upload").addEventListener("click", () => attempt("upload", () => upload(false)));
$("upload-broken").addEventListener("click", () => attempt("upload", () => upload(true)));
$("cancel").addEventListener("click", () => {
  endUpload("cancel", "Upload cancelled.");
  $("upload").focus();
});

$("share").addEventListener("click", () => attempt("share", () => {
  const { name } = selected;
  play("send");
  say(`${name} sent to Sam.`);
  later(2, () => {
    if (!online()) return;
    play("message");
    say(`Sam: “Got ${name}, thanks!”`);
  });
}));

$("link").addEventListener("click", () => attempt("link", () => {
  play("success");
  say(`Link to ${selected.name} copied. (Not really: this is a pretend app.)`);
}));

$("delete").addEventListener("click", () => attempt("delete", () => {
  $("confirm-title").textContent = `Delete ${selected.name}?`;
  play("danger");
  $("confirm").showModal();
}));

let confirmed = false;
$("confirm-no").addEventListener("click", () => $("confirm").close());
$("confirm-yes").addEventListener("click", () => {
  confirmed = true;
  $("confirm").close();
});
// Also runs when the dialog is dismissed with Escape.
$("confirm").addEventListener("close", () => {
  if (confirmed) {
    const { name } = selected;
    files = files.filter((file) => file !== selected);
    selected = null;
    play("delete");
    say(`${name} deleted.`);
    draw();
  } else {
    play("close");
    say(`${selected.name} kept.`);
  }
  confirmed = false;
});

$("storage-info").addEventListener("click", () => {
  play("info");
  say("Every file you upload counts, up to 100 MB.");
});

$("settings-button").addEventListener("click", () => {
  const open = $("settings").hidden;
  $("settings").hidden = !open;
  $("settings-button").setAttribute("aria-expanded", String(open));
  play(open ? "open" : "close");
});

$("online").addEventListener("change", () => {
  if (online()) {
    play("connect");
    say("Connected.");
  } else {
    const wasUploading = transfer !== null;
    stopUpload();
    play("disconnect");
    say(wasUploading ? "Upload stopped: you went offline." : "Disconnected.");
  }
  draw();
});

$("keep").addEventListener("change", ({ target }) => {
  play(target.checked ? "toggle-on" : "toggle-off");
  say(target.checked ? "Copies are kept on this device." : "Copies are no longer kept on this device.");
});

$("remind").addEventListener("click", () => {
  play("click");
  say("You will be reminded in 3 seconds.");
  later(3, () => { play("reminder"); say("This is your reminder."); });
});

// ---- Adjusting every sound ----

function readTuning() {
  const semitones = $("pitch").valueAsNumber;
  tuning = { pitch: semitones * 100, length: $("length").valueAsNumber, brightness: $("brightness").valueAsNumber };
  const signed = (number) => (number > 0 ? `+${number}` : String(number).replace("-", "\u2212"));
  const texts = {
    pitch: semitones === 0 ? "unchanged" : `${signed(semitones)} ${Math.abs(semitones) === 1 ? "semitone" : "semitones"}`,
    length: tuning.length === 1 ? "unchanged" : `${Math.round(tuning.length * 100)}%`,
    brightness: tuning.brightness === 0 ? "unchanged" : signed(tuning.brightness),
  };
  for (const [id, text] of Object.entries(texts)) {
    $(`${id}-value`).textContent = text;
    $(id).setAttribute("aria-valuetext", text);
  }
  buffers.clear();
  updateOwn();
}

for (const id of ["pitch", "length", "brightness"]) {
  $(id).addEventListener("input", readTuning);
  $(id).addEventListener("change", () => play(last.event, last.cents));
}
$("reset").addEventListener("click", () => {
  $("pitch").value = 0;
  $("length").value = 1;
  $("brightness").value = 0;
  readTuning();
  play(last.event, last.cents);
});

// ---- Your own sound ----

const MAX_FILE = 5e6; // bytes
const MAX_SECONDS = 30;
const MIN_RATE = 44_100; // below this, events mixed into a file would sound dull
const SILENCE = 0.01; // share of the peak that counts as silence at the ends

let clip = null; // { name, samples, rate, direct }, where direct means that earcon reads the file itself
let loading = 0; // counts files, so that only the last one chosen is used
let ownSource = null;

/** Length of an audio file, read from its header without decoding it all. */
function measure(file) {
  return new Promise((resolve, reject) => {
    const player = new Audio();
    const url = URL.createObjectURL(file);
    const finish = (settle, value) => {
      URL.revokeObjectURL(url);
      settle(value);
    };
    player.preload = "metadata";
    player.onloadedmetadata = () => finish(resolve, player.duration);
    player.onerror = () => finish(reject, new Error("unreadable"));
    player.src = url;
  });
}

/** Copies the last sound out of WebAssembly memory. */
const takeSamples = (length) => new Float32Array(wasm.memory.buffer, wasm.samples_start(), length).slice();

/** Reads a file with earcon, as the code shown will. Null if it needs converting. */
function readWav(bytes) {
  const start = wasm.file_start(bytes.length);
  new Uint8Array(wasm.memory.buffer, start, bytes.length).set(bytes);
  const length = wasm.read_wav();
  const rate = wasm.samples_rate();
  if (length === 0 || rate < MIN_RATE) return null;
  return { samples: takeSamples(length), rate, direct: true };
}

async function readFile(file) {
  if (file.size > MAX_FILE) throw new UserError(`${file.name} is larger than 5 MB.`);
  const unreadable = () => { throw new UserError(`${file.name} could not be read as audio. Try saving it as WAV or MP3.`); };
  const tooLong = () => { throw new UserError(`${file.name} is longer than 30 seconds, or its length is unknown.`); };
  const bytes = await file.arrayBuffer().catch(unreadable);
  const wav = readWav(new Uint8Array(bytes));
  if (wav) return wav.samples.length <= MAX_SECONDS * wav.rate ? wav : tooLong();
  // Checked before decoding: a small compressed file can hold hours of sound.
  const seconds = await measure(file).catch(unreadable);
  if (!(seconds <= MAX_SECONDS)) tooLong();
  const decoder = new OfflineAudioContext(1, 1, wasm.sample_rate());
  const decoded = await decoder.decodeAudioData(bytes).catch(unreadable);
  const samples = new Float32Array(Math.min(decoded.length, MAX_SECONDS * wasm.sample_rate()));
  for (let channel = 0; channel < decoded.numberOfChannels; channel += 1) {
    const data = decoded.getChannelData(channel);
    for (let i = 0; i < samples.length; i += 1) samples[i] += data[i] / decoded.numberOfChannels;
  }
  return { samples, rate: wasm.sample_rate(), direct: false };
}

class UserError extends Error {}

/** First and last position that is not silence, or null if there is none. */
function audible(samples) {
  const peak = samples.reduce((most, sample) => Math.max(most, Math.abs(sample)), 0);
  if (peak < 0.0001) return null;
  const loud = (sample) => Math.abs(sample) > peak * SILENCE;
  return [samples.findIndex(loud), samples.findLastIndex(loud) + 1];
}

async function openFile(file) {
  if (!file || !wasm) return;
  loading += 1;
  const turn = loading;
  const tell = (text) => { $("file-status").textContent = text; };
  tell(`Reading ${file.name}.`);
  try {
    const read = await readFile(file);
    if (turn !== loading) return;
    const { samples, rate } = read;
    const range = audible(samples);
    if (!range) throw new UserError(`${file.name} is silent.`);
    clip = { name: file.name, ...read };
    const start = wasm.clip_start(samples.length, rate);
    new Float32Array(wasm.memory.buffer, start, samples.length).set(samples);
    for (const id of ["trim-start", "trim-end"]) $(id).max = Math.ceil((samples.length / rate) * 100) / 100;
    $("trim-start").value = Math.floor((range[0] / rate) * 100) / 100;
    $("trim-end").value = Math.ceil((range[1] / rate) * 100) / 100;
    $("editor").hidden = false;
    tell(`${file.name} is ready. Silence at its ends is left out.`);
    updateOwn();
  } catch (error) {
    if (turn !== loading) return;
    if (!(error instanceof UserError)) console.error(error);
    tell(error instanceof UserError ? error.message : `${file.name} could not be opened.`);
  }
}

const DURING = 0;
const AFTER = 1;
const BEFORE = 2;
const MAX_LAYERS = 8;

/** The events in the mix, in the order in which they are added to it. */
function layers() {
  const list = [...$("layers").children].map((row) => {
    const field = (name) => row.querySelector(`[data-field="${name}"]`);
    const number = (name) => {
      const { value, min, max } = field(name);
      return Math.min(Number(max), Math.max(Number(min), Number(value)));
    };
    const ms = (name) => Math.round(number(name) * 1000);
    return {
      event: field("event").value, place: Number(field("place").value),
      offset: ms("offset"), times: Math.round(number("times")), gap: ms("gap"),
    };
  });
  const placed = (place) => list.filter((layer) => layer.place === place);
  // Events before the file come last, so that they do not move the others. In
  // reverse, so that the first one listed is the first one heard.
  return [...placed(DURING), ...placed(AFTER), ...placed(BEFORE).reverse()];
}

/** The part of the file that is kept, in milliseconds. */
const trimmed = () => ["trim-start", "trim-end"].map((id) => Math.round($(id).valueAsNumber * 1000));

/** Builds the mix in WebAssembly and returns its number of samples. */
function compose() {
  wasm.mix_start();
  wasm.mix_trim(...trimmed());
  let length = wasm.mix_level($("own-level").valueAsNumber);
  for (const { event, place, offset, times, gap } of layers()) {
    length = wasm.mix_event(place, offset, times, gap, themes.indexOf(theme), events.indexOf(event),
      tuning.pitch, tuning.length, tuning.brightness);
  }
  return length;
}

/** The code that makes the same mix from the file. */
function mixCode() {
  const list = layers();
  const name = (event) => event.replaceAll("-", "_");
  const repeated = ({ event, times, gap }) => {
    if (times === 1) return name(event);
    if (gap === 0) return `${name(event)}.repeat(${times})`;
    return `${name(event)}.pad(${gap.toFixed(1)}).repeat(${times - 1}).then(&${name(event)})`;
  };
  const padded = (offset) => (offset === 0 ? "" : `.pad(${offset.toFixed(1)})`);
  const lines = [list.length ? "use earcon::{Event, Sound, Theme};" : "use earcon::Sound;", ""];
  if (list.length) lines.push(themeCode());
  for (const event of new Set(list.map((layer) => layer.event))) {
    lines.push(`let ${name(event)} = theme.render(Event::${variant(event)});`);
  }
  if (list.length) lines.push("");
  const file = clip.direct ? clip.name.replace(/["\\]/g, "\\$&") : ownFileName("converted");
  const [from, to] = trimmed();
  const whole = from === 0 && to >= (clip.samples.length / clip.rate) * 1000;
  const trim = whole ? "" : `.trim(${from.toFixed(1)}, ${to.toFixed(1)})`;
  lines.push(`let sound = Sound::from_wav(include_bytes!("${file}"))?;`);
  lines.push(`let sound = sound${trim}.level(${decimal($("own-level").valueAsNumber)});`);
  for (const layer of list) {
    const event = repeated(layer);
    const mixed = {
      [DURING]: layer.offset === 0 ? `sound.mix(&${event})` : `sound.mix_at(&${event}, ${layer.offset.toFixed(1)})`,
      [AFTER]: `sound${padded(layer.offset)}.then(&${event})`,
      [BEFORE]: `${event}${padded(layer.offset)}.then(&sound)`,
    }[layer.place];
    lines.push(`let sound = ${mixed};`);
  }
  lines.push("let samples = sound.samples(); // mono", "let rate = sound.sample_rate();");
  return lines.join("\n");
}

function ownFileName(ending) {
  const base = clip.name.replace(/\.[^.]*$/, "").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "");
  return `${base.slice(0, 40) || "sound"}-${ending}.wav`;
}

/** Shows only the fields that matter, and names each row for screen readers. */
function labelLayers() {
  const rows = [...$("layers").children];
  rows.forEach((row, i) => {
    const field = (name) => row.querySelector(`[data-field="${name}"]`);
    row.setAttribute("aria-label", `Event ${i + 1} in the mix`);
    row.querySelector("[data-offset-label]").textContent = Number(field("place").value) === DURING ? "Starts at" : "Gap to it";
    row.querySelector("[data-gap]").hidden = Number(field("times").value) <= 1;
  });
  $("no-layers").hidden = rows.length > 0;
  $("add-layer").disabled = rows.length >= MAX_LAYERS;
}

function addLayer() {
  const row = $("layer").content.firstElementChild.cloneNode(true);
  const event = row.querySelector('[data-field="event"]');
  event.append(...events.map((name) => new Option(variant(name), name)));
  event.value = "success";
  row.addEventListener("input", updateOwn);
  row.addEventListener("change", ({ target }) => {
    if (target.type === "number") {
      // Shows the value that is used when the typed one is out of range.
      const value = Math.min(Number(target.max), Math.max(Number(target.min), Number(target.value)));
      target.value = target.step === "1" ? Math.round(value) : value;
      updateOwn();
    }
    playResult();
  });
  row.querySelector("button").addEventListener("click", () => {
    row.remove();
    stopOwn();
    updateOwn();
    $("add-layer").focus();
  });
  $("layers").append(row);
  updateOwn();
  event.focus();
  playResult();
}

function updateOwn() {
  if (!clip) return;
  const seconds = (id) => `${$(id).valueAsNumber.toFixed(2)} s`;
  for (const id of ["trim-start", "trim-end"]) {
    $(`${id}-value`).textContent = seconds(id);
    $(id).setAttribute("aria-valuetext", seconds(id));
  }
  $("own-level-value").textContent = $("own-level").valueAsNumber.toFixed(2);
  labelLayers();
  const length = compose();
  $("own-size").textContent = `The result is ${(length / wasm.samples_rate()).toFixed(2)} seconds long, a ${Math.ceil((44 + length * 2) / 1000)} KB file.`;
  $("own-snippet").textContent = mixCode();
  $("file-help").textContent = clip.direct
    ? `Copy the code and put ${clip.name} next to it. There is nothing to download.`
    : "Your file has to be converted first: earcon reads WAV files, and events sound best at 44.1 kHz or more. Save it as WAV and put it next to your code.";
  $("convert-row").hidden = clip.direct;
  drawWave();
}

function drawWave() {
  const canvas = $("wave");
  const scale = window.devicePixelRatio || 1;
  const width = Math.round(canvas.clientWidth * scale);
  const height = Math.round(canvas.clientHeight * scale);
  if (!clip || width === 0) return;
  canvas.width = width;
  canvas.height = height;
  const pen = canvas.getContext("2d");
  // The two colours are set on elements, because canvas cannot read light-dark().
  const kept = getComputedStyle($("own-play")).backgroundColor;
  const cut = getComputedStyle($("own-size")).color;
  const { samples, rate } = clip;
  const [from, to] = [$("trim-start").valueAsNumber * rate, $("trim-end").valueAsNumber * rate];
  const peak = samples.reduce((most, sample) => Math.max(most, Math.abs(sample)), 0);
  const bar = 3 * scale;
  for (let x = 0; x < width; x += bar) {
    const first = Math.floor((x / width) * samples.length);
    const end = Math.max(first + 1, Math.floor(((x + bar) / width) * samples.length));
    let most = 0;
    for (let i = first; i < end && i < samples.length; i += 1) most = Math.max(most, Math.abs(samples[i]));
    const tall = Math.max(scale, (most / peak) * height * 0.9);
    const inside = first >= from && first < to;
    pen.fillStyle = inside ? kept : cut;
    pen.globalAlpha = inside ? 1 : 0.35;
    pen.fillRect(x, (height - tall) / 2, bar - scale, tall);
  }
}

function stopOwn() {
  ownSource?.stop();
  ownSource = null;
}

function playOwn(samples, rate) {
  stopComparing();
  stopOwn();
  if (samples.length === 0) return;
  openAudio();
  const buffer = audio.createBuffer(1, samples.length, rate);
  buffer.copyToChannel(samples, 0);
  const source = playBuffer(buffer);
  source.onended = () => { if (ownSource === source) ownSource = null; };
  ownSource = source;
}

function playResult() {
  if (!clip) return;
  const length = compose();
  playOwn(takeSamples(length), wasm.samples_rate());
}

$("file").addEventListener("change", ({ target }) => {
  openFile(target.files[0]);
  target.value = ""; // so that the same file can be chosen again
});
for (const [type, over] of [["dragover", true], ["dragleave", false], ["drop", false]]) {
  $("drop").addEventListener(type, (event) => {
    event.preventDefault();
    $("drop").classList.toggle("over", over);
    if (type === "drop") openFile(event.dataTransfer.files[0]);
  });
}
// The start and end sliders push each other along, so they never cross.
$("trim-start").addEventListener("input", () => {
  if ($("trim-end").valueAsNumber < $("trim-start").valueAsNumber + 0.02) $("trim-end").value = $("trim-start").valueAsNumber + 0.02;
  if ($("trim-end").valueAsNumber < $("trim-start").valueAsNumber + 0.02) $("trim-start").value = $("trim-end").valueAsNumber - 0.02;
});
$("trim-end").addEventListener("input", () => {
  if ($("trim-start").valueAsNumber > $("trim-end").valueAsNumber - 0.02) $("trim-start").value = $("trim-end").valueAsNumber - 0.02;
  if ($("trim-start").valueAsNumber > $("trim-end").valueAsNumber - 0.02) $("trim-end").value = $("trim-start").valueAsNumber + 0.02;
});
for (const id of ["trim-start", "trim-end", "own-level"]) {
  $(id).addEventListener("input", updateOwn);
  $(id).addEventListener("change", playResult);
}
$("own-play").addEventListener("click", playResult);
$("own-original").addEventListener("click", () => playOwn(clip.samples, clip.rate));
/** Saves the last sound built in WebAssembly as a WAV file. */
function download(name) {
  const length = wasm.encode_wav();
  const wav = new Uint8Array(wasm.memory.buffer, wasm.wav_start(), length).slice();
  const link = document.createElement("a");
  link.href = URL.createObjectURL(new Blob([wav], { type: "audio/wav" }));
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 10_000);
}

$("add-layer").addEventListener("click", addLayer);
$("own-download").addEventListener("click", () => {
  compose();
  download(ownFileName("mixed"));
});
$("convert").addEventListener("click", () => {
  wasm.mix_start();
  download(ownFileName("converted"));
});
$("own-remove").addEventListener("click", () => {
  stopOwn();
  loading += 1;
  clip = null;
  wasm.clip_start(0, 0);
  $("editor").hidden = true;
  $("file-status").textContent = "File removed.";
  $("file").focus();
});
$("own-copy").addEventListener("click", ({ target }) => copy(target, $("own-snippet").textContent));
window.addEventListener("resize", drawWave);
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", drawWave);

// ---- Themes, events and code ----

function buildThemes() {
  for (const name of themes) {
    const label = document.createElement("label");
    label.className = "theme";
    const input = document.createElement("input");
    input.type = "radio";
    input.name = "theme";
    input.checked = name === theme;
    input.addEventListener("change", () => {
      theme = name;
      updateOwn();
      play(last.event, last.cents);
    });
    const text = document.createElement("span");
    text.textContent = name;
    label.append(input, text);
    $("themes").append(label);
  }
}

function buildEvents() {
  const grouped = new Set(Object.values(GROUPS).flat());
  const groups = { ...GROUPS, Activity: events.filter((event) => !grouped.has(event)) };
  for (const [title, names] of Object.entries(groups)) {
    const group = document.createElement("div");
    group.className = "group";
    const heading = document.createElement("h3");
    heading.textContent = title;
    const buttons = document.createElement("div");
    for (const event of names.filter((name) => events.includes(name))) {
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = variant(event);
      button.addEventListener("click", () => play(event));
      buttons.append(button);
    }
    group.append(heading, buttons);
    $("events").append(group);
  }
}

$("volume").addEventListener("input", setVolume);
$("volume").addEventListener("change", () => {
  if (!comparison && !ownSource) sound(last.event, { cents: last.cents });
});
$("compare").addEventListener("click", compare);
$("copy-code").addEventListener("click", ({ target }) => copy(target, $("snippet").textContent));
for (const button of document.querySelectorAll("[data-copy]")) {
  button.addEventListener("click", () => copy(button, button.dataset.copy));
}

draw();
readTuning();
try {
  await load();
  buildThemes();
  buildEvents();
  showCode();
  $("last").textContent = "nothing yet";
  $("heard").textContent = "none yet";
} catch (error) {
  console.error(error);
  $("problem").textContent = "The sounds could not be loaded. Reload the page to try again.";
  $("problem").hidden = false;
}
