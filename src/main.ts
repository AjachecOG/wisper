import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

type LanguageMode = "auto" | "pl" | "en";
type OutputMode = "paste" | "copy";
type EngineMode = "local" | "cloud";
type RecordingMode = "toggle" | "push-to-talk";

interface Settings {
  microphone: string;
  engine: EngineMode;
  whisperModel: string;
  groqApiKey: string;
  recordingMode: RecordingMode;
  languageMode: LanguageMode;
  outputMode: OutputMode;
  historyEnabled: boolean;
  cloudFallbackEnabled: boolean;
  onboardingCompleted: boolean;
  hotkey: string;
}

interface MicDevice {
  name: string;
  is_default: boolean;
}

interface DownloadProgress {
  downloaded: number;
  total: number;
  percent: number;
}

interface HistoryEntry {
  id: string;
  text: string;
  engine: string;
  languageMode: string;
  createdAt: number;
}

interface SetupStatus {
  nodeAvailable: boolean;
  cargoAvailable: boolean;
  cmakeAvailable: boolean;
  msvcAvailable: boolean;
  selectedModelDownloaded: boolean;
  sidecarReady: boolean;
  summary: string;
  recommendedAction: string;
}

const appWindow = getCurrentWindow();

const statusDot = byId<HTMLSpanElement>("status-dot");
const statusText = byId<HTMLSpanElement>("status-text");
const titlebar = byId<HTMLDivElement>("titlebar");
const sidebar = byId<HTMLDivElement>("sidebar");

const navItems = Array.from(document.querySelectorAll<HTMLButtonElement>(".nav-item"));
const sections = Array.from(document.querySelectorAll<HTMLElement>(".content-section"));

const micSelect = byId<HTMLSelectElement>("mic-select");
const onboardingMicSelect = byId<HTMLSelectElement>("onboarding-mic-select");

const engineLocal = byId<HTMLButtonElement>("engine-local");
const engineCloud = byId<HTMLButtonElement>("engine-cloud");
const onboardingEngineLocal = byId<HTMLButtonElement>("onboarding-engine-local");
const onboardingEngineCloud = byId<HTMLButtonElement>("onboarding-engine-cloud");

const localSettings = byId<HTMLDivElement>("local-settings");
const cloudSettings = byId<HTMLDivElement>("cloud-settings");
const onboardingLocalWrap = byId<HTMLDivElement>("onboarding-local-wrap");
const onboardingCloudWrap = byId<HTMLLabelElement>("onboarding-cloud-wrap");

const modelSelect = byId<HTMLSelectElement>("model-select");
const onboardingModelSelect = byId<HTMLSelectElement>("onboarding-model-select");
const downloadBtn = byId<HTMLButtonElement>("download-btn");
const onboardingDownloadBtn = byId<HTMLButtonElement>("onboarding-download-btn");
const downloadProgress = byId<HTMLDivElement>("download-progress");
const onboardingDownloadProgress = byId<HTMLDivElement>("onboarding-download-progress");
const progressFill = byId<HTMLDivElement>("progress-fill");
const onboardingProgressFill = byId<HTMLDivElement>("onboarding-progress-fill");
const progressText = byId<HTMLSpanElement>("progress-text");
const onboardingProgressText = byId<HTMLSpanElement>("onboarding-progress-text");

const groqKey = byId<HTMLInputElement>("groq-key");
const onboardingGroqKey = byId<HTMLInputElement>("onboarding-groq-key");

const modeToggle = byId<HTMLButtonElement>("mode-toggle");
const modePtt = byId<HTMLButtonElement>("mode-ptt");

const hotkeyText = byId<HTMLElement>("hotkey-text");
const onboardingHotkeyText = byId<HTMLElement>("onboarding-hotkey-text");
const captureHotkeyBtn = byId<HTMLButtonElement>("capture-hotkey-btn");
const onboardingCaptureHotkeyBtn = byId<HTMLButtonElement>("onboarding-capture-hotkey-btn");

const outputPaste = byId<HTMLButtonElement>("output-paste");
const outputCopy = byId<HTMLButtonElement>("output-copy");
const historyOn = byId<HTMLButtonElement>("history-on");
const historyOff = byId<HTMLButtonElement>("history-off");
const fallbackOn = byId<HTMLButtonElement>("fallback-on");
const fallbackOff = byId<HTMLButtonElement>("fallback-off");

const langAuto = byId<HTMLButtonElement>("lang-auto");
const langPl = byId<HTMLButtonElement>("lang-pl");
const langEn = byId<HTMLButtonElement>("lang-en");
const onboardingLangAuto = byId<HTMLButtonElement>("onboarding-lang-auto");
const onboardingLangPl = byId<HTMLButtonElement>("onboarding-lang-pl");
const onboardingLangEn = byId<HTMLButtonElement>("onboarding-lang-en");

const refreshSetupBtn = byId<HTMLButtonElement>("refresh-setup-btn");
const setupSummary = byId<HTMLDivElement>("setup-summary");
const setupAction = byId<HTMLDivElement>("setup-action");
const clearHistoryBtn = byId<HTMLButtonElement>("clear-history-btn");
const historyList = byId<HTMLDivElement>("history-list");
const historyEmpty = byId<HTMLDivElement>("history-empty");

const onboardingBackdrop = byId<HTMLDivElement>("onboarding-backdrop");
const onboardingFinishBtn = byId<HTMLButtonElement>("onboarding-finish-btn");

let currentSettings: Settings;
let currentHistory: HistoryEntry[] = [];
let currentSetupStatus: SetupStatus | null = null;
let isDownloadingModel = false;
let hotkeyCaptureTarget: "main" | "onboarding" | null = null;

titlebar.addEventListener("mousedown", (event) => {
  if ((event.target as HTMLElement).closest("button, select, input")) {
    return;
  }
  appWindow.startDragging();
});

sidebar.addEventListener("mousedown", (event) => {
  if ((event.target as HTMLElement).closest("button, select, input")) {
    return;
  }
  appWindow.startDragging();
});

navItems.forEach((item) => {
  item.addEventListener("click", () => {
    const section = item.dataset.section;
    if (section) {
      selectSection(section);
    }
  });
});

historyList.addEventListener("click", async (event) => {
  const button = (event.target as HTMLElement).closest<HTMLButtonElement>("[data-action][data-id]");
  if (!button) {
    return;
  }

  const { action, id } = button.dataset;
  if (!action || !id) {
    return;
  }

  if (action === "copy") {
    await invoke("copy_history_item", { entryId: id });
  }

  if (action === "paste") {
    await invoke("paste_history_item", { entryId: id });
  }
});

window.addEventListener("keydown", async (event) => {
  if (!hotkeyCaptureTarget) {
    return;
  }

  event.preventDefault();

  const shortcut = buildShortcut(event);
  if (!shortcut) {
    return;
  }

  try {
    currentSettings = await invoke<Settings>("update_hotkey", { hotkey: shortcut });
    syncSettingsToUi();
  } catch (error) {
    console.error("Hotkey update failed:", error);
  } finally {
    hotkeyCaptureTarget = null;
    updateHotkeyCaptureButtons();
  }
});

engineLocal.addEventListener("click", async () => {
  setEngine("local");
  await persistSettings();
});

engineCloud.addEventListener("click", async () => {
  setEngine("cloud");
  await persistSettings();
});

onboardingEngineLocal.addEventListener("click", async () => {
  setEngine("local");
  await persistSettings();
});

onboardingEngineCloud.addEventListener("click", async () => {
  setEngine("cloud");
  await persistSettings();
});

langAuto.addEventListener("click", async () => {
  setLanguageMode("auto");
  await persistSettings();
});

langPl.addEventListener("click", async () => {
  setLanguageMode("pl");
  await persistSettings();
});

langEn.addEventListener("click", async () => {
  setLanguageMode("en");
  await persistSettings();
});

onboardingLangAuto.addEventListener("click", async () => {
  setLanguageMode("auto");
  await persistSettings();
});

onboardingLangPl.addEventListener("click", async () => {
  setLanguageMode("pl");
  await persistSettings();
});

onboardingLangEn.addEventListener("click", async () => {
  setLanguageMode("en");
  await persistSettings();
});

outputPaste.addEventListener("click", async () => {
  setOutputMode("paste");
  await persistSettings();
});

outputCopy.addEventListener("click", async () => {
  setOutputMode("copy");
  await persistSettings();
});

historyOn.addEventListener("click", async () => {
  currentSettings.historyEnabled = true;
  syncSettingsToUi();
  await persistSettings();
});

historyOff.addEventListener("click", async () => {
  currentSettings.historyEnabled = false;
  syncSettingsToUi();
  await persistSettings();
});

fallbackOn.addEventListener("click", async () => {
  currentSettings.cloudFallbackEnabled = true;
  syncSettingsToUi();
  await persistSettings();
});

fallbackOff.addEventListener("click", async () => {
  currentSettings.cloudFallbackEnabled = false;
  syncSettingsToUi();
  await persistSettings();
});

modeToggle.addEventListener("click", async () => {
  currentSettings.recordingMode = "toggle";
  syncSettingsToUi();
  await persistSettings();
});

modePtt.addEventListener("click", async () => {
  currentSettings.recordingMode = "push-to-talk";
  syncSettingsToUi();
  await persistSettings();
});

micSelect.addEventListener("change", async () => {
  currentSettings.microphone = micSelect.value;
  syncSettingsToUi();
  await persistSettings();
});

onboardingMicSelect.addEventListener("change", async () => {
  currentSettings.microphone = onboardingMicSelect.value;
  syncSettingsToUi();
  await persistSettings();
});

modelSelect.addEventListener("change", async () => {
  currentSettings.whisperModel = modelSelect.value;
  syncSettingsToUi();
  await persistSettings();
});

onboardingModelSelect.addEventListener("change", async () => {
  currentSettings.whisperModel = onboardingModelSelect.value;
  syncSettingsToUi();
  await persistSettings();
});

groqKey.addEventListener("change", async () => {
  currentSettings.groqApiKey = groqKey.value;
  syncSettingsToUi();
  await persistSettings();
});

onboardingGroqKey.addEventListener("change", async () => {
  currentSettings.groqApiKey = onboardingGroqKey.value;
  syncSettingsToUi();
  await persistSettings();
});

downloadBtn.addEventListener("click", async () => {
  await downloadSelectedModel();
});

onboardingDownloadBtn.addEventListener("click", async () => {
  await downloadSelectedModel();
});

captureHotkeyBtn.addEventListener("click", () => {
  hotkeyCaptureTarget = "main";
  updateHotkeyCaptureButtons();
});

onboardingCaptureHotkeyBtn.addEventListener("click", () => {
  hotkeyCaptureTarget = "onboarding";
  updateHotkeyCaptureButtons();
});

refreshSetupBtn.addEventListener("click", async () => {
  await loadSetupStatus();
});

clearHistoryBtn.addEventListener("click", async () => {
  await invoke("clear_history");
  await loadHistory();
});

onboardingFinishBtn.addEventListener("click", async () => {
  await persistSettings();
  currentSettings = await invoke<Settings>("complete_onboarding");
  syncSettingsToUi();
  await loadSetupStatus();
});

listen<string>("recording-state", (event) => {
  const state = event.payload;
  statusDot.className = "";

  if (state === "Recording") {
    statusDot.classList.add("recording");
    statusText.textContent = "Recording...";
    return;
  }

  if (state === "Transcribing") {
    statusDot.classList.add("transcribing");
    statusText.textContent = "Transcribing...";
    return;
  }

  statusDot.classList.add("ready");
  statusText.textContent = "Ready";
});

listen<DownloadProgress>("download-progress", (event) => {
  const percent = Math.round(event.payload.percent);
  progressFill.style.width = `${percent}%`;
  onboardingProgressFill.style.width = `${percent}%`;
  progressText.textContent = `${percent}%`;
  onboardingProgressText.textContent = `${percent}%`;
});

listen<HistoryEntry[]>("history-updated", (event) => {
  currentHistory = event.payload;
  renderHistory();
});

listen<string>("navigate-section", (event) => {
  selectSection(event.payload);
});

void initialize();

async function initialize() {
  currentSettings = await invoke<Settings>("get_settings");
  await populateMicrophones();
  syncSettingsToUi();
  await Promise.all([checkModelStatus(), loadHistory(), loadSetupStatus()]);
}

async function populateMicrophones() {
  const microphones = await invoke<MicDevice[]>("list_microphones");
  populateSelect(micSelect, microphones);
  populateSelect(onboardingMicSelect, microphones);
}

function populateSelect(target: HTMLSelectElement, microphones: MicDevice[]) {
  target.innerHTML = "";
  microphones.forEach((microphone) => {
    const option = document.createElement("option");
    option.value = microphone.name;
    option.textContent = microphone.name + (microphone.is_default ? " (default)" : "");
    target.appendChild(option);
  });
}

async function persistSettings() {
  currentSettings = await invoke<Settings>("save_settings", { settings: currentSettings });
  syncSettingsToUi();
  await checkModelStatus();
  await loadSetupStatus();
}

function syncSettingsToUi() {
  micSelect.value = currentSettings.microphone;
  onboardingMicSelect.value = currentSettings.microphone;

  modelSelect.value = currentSettings.whisperModel;
  onboardingModelSelect.value = currentSettings.whisperModel;
  groqKey.value = currentSettings.groqApiKey;
  onboardingGroqKey.value = currentSettings.groqApiKey;

  setEngineState(currentSettings.engine);
  setLanguageState(currentSettings.languageMode);
  setOutputModeState(currentSettings.outputMode);
  setHistoryState(currentSettings.historyEnabled);
  setFallbackState(currentSettings.cloudFallbackEnabled);
  setRecordingModeState(currentSettings.recordingMode);

  hotkeyText.textContent = formatHotkeyDisplay(currentSettings.hotkey);
  onboardingHotkeyText.textContent = formatHotkeyDisplay(currentSettings.hotkey);
  updateHotkeyCaptureButtons();
  updateOnboardingVisibility();
}

function setEngine(engine: EngineMode) {
  currentSettings.engine = engine;
  syncSettingsToUi();
}

function setEngineState(engine: EngineMode) {
  engineLocal.classList.toggle("active", engine === "local");
  engineCloud.classList.toggle("active", engine === "cloud");
  onboardingEngineLocal.classList.toggle("active", engine === "local");
  onboardingEngineCloud.classList.toggle("active", engine === "cloud");

  localSettings.classList.toggle("hidden", engine !== "local");
  cloudSettings.classList.toggle("hidden", false);
  onboardingLocalWrap.classList.toggle("hidden", engine !== "local");
  onboardingCloudWrap.classList.toggle("hidden", engine !== "cloud");
}

function setLanguageMode(languageMode: LanguageMode) {
  currentSettings.languageMode = languageMode;
  syncSettingsToUi();
}

function setLanguageState(languageMode: LanguageMode) {
  langAuto.classList.toggle("active", languageMode === "auto");
  langPl.classList.toggle("active", languageMode === "pl");
  langEn.classList.toggle("active", languageMode === "en");

  onboardingLangAuto.classList.toggle("active", languageMode === "auto");
  onboardingLangPl.classList.toggle("active", languageMode === "pl");
  onboardingLangEn.classList.toggle("active", languageMode === "en");
}

function setOutputMode(outputMode: OutputMode) {
  currentSettings.outputMode = outputMode;
  syncSettingsToUi();
}

function setOutputModeState(outputMode: OutputMode) {
  outputPaste.classList.toggle("active", outputMode === "paste");
  outputCopy.classList.toggle("active", outputMode === "copy");
}

function setHistoryState(enabled: boolean) {
  historyOn.classList.toggle("active", enabled);
  historyOff.classList.toggle("active", !enabled);
}

function setFallbackState(enabled: boolean) {
  fallbackOn.classList.toggle("active", enabled);
  fallbackOff.classList.toggle("active", !enabled);
}

function setRecordingModeState(mode: RecordingMode) {
  modeToggle.classList.toggle("active", mode === "toggle");
  modePtt.classList.toggle("active", mode === "push-to-talk");
}

function updateHotkeyCaptureButtons() {
  captureHotkeyBtn.textContent = hotkeyCaptureTarget === "main" ? "Press keys..." : "Capture hotkey";
  onboardingCaptureHotkeyBtn.textContent =
    hotkeyCaptureTarget === "onboarding" ? "Press keys..." : "Capture hotkey";
}

function updateOnboardingVisibility() {
  onboardingBackdrop.classList.toggle("hidden", currentSettings.onboardingCompleted);
}

async function checkModelStatus() {
  const downloaded = await invoke<boolean>("check_model_downloaded", {
    modelSize: currentSettings.whisperModel,
  });

  updateDownloadButtons(downloaded);
}

function updateDownloadButtons(downloaded: boolean) {
  downloadBtn.textContent = downloaded ? "Downloaded" : "Download";
  onboardingDownloadBtn.textContent = downloaded ? "Downloaded" : "Download";
  downloadBtn.disabled = downloaded || isDownloadingModel;
  onboardingDownloadBtn.disabled = downloaded || isDownloadingModel;
}

async function downloadSelectedModel() {
  if (isDownloadingModel) {
    return;
  }

  isDownloadingModel = true;
  updateDownloadButtons(false);
  downloadProgress.classList.remove("hidden");
  onboardingDownloadProgress.classList.remove("hidden");
  progressFill.style.width = "0%";
  onboardingProgressFill.style.width = "0%";
  progressText.textContent = "0%";
  onboardingProgressText.textContent = "0%";

  try {
    await invoke("download_model", { modelSize: currentSettings.whisperModel });
  } catch (error) {
    console.error("Model download failed:", error);
  } finally {
    isDownloadingModel = false;
    downloadProgress.classList.add("hidden");
    onboardingDownloadProgress.classList.add("hidden");
    await checkModelStatus();
    await loadSetupStatus();
  }
}

async function loadHistory() {
  currentHistory = await invoke<HistoryEntry[]>("get_history");
  renderHistory();
}

function renderHistory() {
  historyList.innerHTML = "";
  historyEmpty.classList.toggle("hidden", currentHistory.length > 0);

  currentHistory.forEach((entry) => {
    const item = document.createElement("article");
    item.className = "history-item";

    const meta = document.createElement("div");
    meta.className = "history-meta";
    meta.innerHTML = `
      <span>${friendlyEngine(entry.engine)}</span>
      <span>${friendlyLanguage(entry.languageMode)}</span>
      <span>${new Date(entry.createdAt).toLocaleString()}</span>
    `;

    const text = document.createElement("p");
    text.className = "history-text";
    text.textContent = entry.text;

    const actions = document.createElement("div");
    actions.className = "history-actions";
    actions.innerHTML = `
      <button class="btn-secondary" data-action="copy" data-id="${entry.id}">Copy</button>
      <button class="btn-primary" data-action="paste" data-id="${entry.id}">Paste again</button>
    `;

    item.append(meta, text, actions);
    historyList.appendChild(item);
  });
}

async function loadSetupStatus() {
  currentSetupStatus = await invoke<SetupStatus>("get_setup_status");

  setupSummary.textContent = currentSetupStatus.summary;
  setupAction.textContent = currentSetupStatus.recommendedAction;

  setSetupCard("setup-node", currentSetupStatus.nodeAvailable, currentSetupStatus.nodeAvailable ? "Ready" : "Missing");
  setSetupCard("setup-cargo", currentSetupStatus.cargoAvailable, currentSetupStatus.cargoAvailable ? "Ready" : "Missing");
  setSetupCard("setup-cmake", currentSetupStatus.cmakeAvailable, currentSetupStatus.cmakeAvailable ? "Ready" : "Missing");
  setSetupCard("setup-msvc", currentSetupStatus.msvcAvailable, currentSetupStatus.msvcAvailable ? "Ready" : "Missing");
  setSetupCard("setup-sidecar", currentSetupStatus.sidecarReady, currentSetupStatus.sidecarReady ? "Ready" : "Missing");
  setSetupCard(
    "setup-model",
    currentSetupStatus.selectedModelDownloaded,
    currentSetupStatus.selectedModelDownloaded ? "Downloaded" : "Not downloaded",
  );
}

function setSetupCard(cardId: string, ok: boolean, text: string) {
  const card = byId<HTMLElement>(cardId);
  card.dataset.status = ok ? "ok" : "missing";
  const value = card.querySelector<HTMLElement>(".setup-value");
  if (value) {
    value.textContent = text;
  }
}

function selectSection(sectionId: string) {
  navItems.forEach((item) => {
    item.classList.toggle("active", item.dataset.section === sectionId);
  });

  sections.forEach((section) => {
    section.classList.toggle("active", section.id === `section-${sectionId}`);
  });
}

function buildShortcut(event: KeyboardEvent): string | null {
  const key = normalizeKey(event);
  if (!key) {
    return null;
  }

  const parts: string[] = [];
  if (event.ctrlKey) parts.push("Ctrl");
  if (event.altKey) parts.push("Alt");
  if (event.shiftKey) parts.push("Shift");
  if (event.metaKey) parts.push("Meta");
  parts.push(key);

  return parts.join("+");
}

function normalizeKey(event: KeyboardEvent): string | null {
  if (["Control", "Shift", "Alt", "Meta"].includes(event.key)) {
    return null;
  }

  if (event.code === "Space" || event.key === " ") {
    return "Space";
  }

  if (event.key.length === 1) {
    return event.key.toUpperCase();
  }

  const aliases: Record<string, string> = {
    Escape: "Esc",
    ArrowUp: "Up",
    ArrowDown: "Down",
    ArrowLeft: "Left",
    ArrowRight: "Right",
  };

  return aliases[event.key] ?? event.key;
}

function formatHotkeyDisplay(hotkey: string) {
  return hotkey.split("CmdOrCtrl").join("Ctrl").split("Meta").join("Win");
}

function friendlyEngine(engine: string) {
  if (engine === "cloud-fallback") {
    return "Cloud fallback";
  }
  return engine === "cloud" ? "Groq Cloud" : "Local Whisper";
}

function friendlyLanguage(languageMode: string) {
  if (languageMode === "pl") return "Polish";
  if (languageMode === "en") return "English";
  return "Auto";
}

function byId<T extends HTMLElement>(id: string): T {
  const element = document.getElementById(id);
  if (!element) {
    throw new Error(`Missing element: ${id}`);
  }
  return element as T;
}
