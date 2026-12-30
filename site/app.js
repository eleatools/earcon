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

/** Plays an event and returns what is playing, or null. */
function sound(event, { cents = 0, inTheme = theme, delay = 0 } = {}) {
  if (!wasm) return null;
  if (!audio) {
    // Browsers only allow this after a click or key press.
    audio = new AudioContext();
    output = audio.createGain();
    output.connect(audio.destination);
    setVolume();
  }
  if (audio.state === "suspended") audio.resume();
  const buffer = render(inTheme, event, cents);
  if (!buffer) return null;
  const source = audio.createBufferSource();
  source.buffer = buffer;
  source.connect(output);
  source.start(audio.currentTime + delay);
  return source;
}

// ---- Comparing themes ----

const PAUSE = 0.35; // seconds between themes
let comparison = null;

/** Plays the last sound in every theme, one after the other. */
function compare() {
  if (comparison) return;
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
  last = { event, cents };
  sound(event, { cents });
  showCode();
}

// ---- Code ----

const decimal = (number) => (Number.isInteger(number) ? number.toFixed(1) : String(number));
const variant = (event) => event.replace(/(^|-)(.)/g, (_, dash, letter) => letter.toUpperCase());

function showCode() {
  const event = `Event::${variant(last.event)}`;
  const changes = [];
  if (tuning.pitch !== 0) changes.push(`transpose(${tuning.pitch.toFixed(1)})`);
  if (tuning.length !== 1) changes.push(`stretch(${decimal(tuning.length)})`);
  if (tuning.brightness !== 0) changes.push(`brighten(${decimal(tuning.brightness)})`);
  const adjusted = [`Theme::${theme}()`, ...changes].join("\n    .");
  const call = last.cents === 0
    ? `theme.render(${event});`
    : `theme\n    .recipe(${event})\n    .clone()\n    .transpose(${last.cents.toFixed(1)}) // in cents, rising with progress\n    .render();`;
  $("last").textContent = `${event} in ${theme}`;
  $("heard").textContent = event;
  $("snippet").textContent =
    `use earcon::{Event, Theme};\n\nlet theme = ${adjusted};\nlet sound = ${call}\nlet samples = sound.samples(); // mono, 48 kHz\nlet wav = sound.to_wav();`;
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
  if (!comparison) sound(last.event, { cents: last.cents });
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
