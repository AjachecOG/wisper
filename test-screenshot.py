from playwright.sync_api import sync_playwright

mock_invoke = """
window.__TAURI_INTERNALS__ = {
  metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
  transformCallback: (cb) => Math.floor(Math.random() * 1e9),
  invoke: async (cmd, args) => {
    if (cmd === 'plugin:event|listen') return 1;
    if (cmd === 'plugin:window|start_dragging') return null;
    if (cmd === 'get_settings') return {
      microphone: 'default', engine: 'local', whisperModel: 'small',
      groqApiKey: '', recordingMode: 'toggle', languageMode: 'auto',
      outputMode: 'paste', historyEnabled: true, cloudFallbackEnabled: false,
      onboardingCompleted: false, hotkey: 'CmdOrCtrl+Shift+Space'
    };
    if (cmd === 'list_microphones') return [{ name: 'default', is_default: true }];
    if (cmd === 'get_history') return [];
    if (cmd === 'get_setup_status') return {
      nodeAvailable: true, cargoAvailable: true, cmakeAvailable: true,
      msvcAvailable: true, selectedModelDownloaded: false, sidecarReady: false,
      summary: 'Windows setup looks good.', recommendedAction: 'You can start dictating now.'
    };
    if (cmd === 'check_model_downloaded') return false;
    return null;
  }
};
window.__TAURI__ = { core: { invoke: window.__TAURI_INTERNALS__.invoke } };
"""

with sync_playwright() as p:
    browser = p.chromium.launch(headless=True)
    context = browser.new_context(viewport={"width": 900, "height": 600})
    context.add_init_script(mock_invoke)
    page = context.new_page()
    page.goto("http://localhost:1420", wait_until="load")
    page.wait_for_timeout(1500)
    page.screenshot(path="C:/Users/Adam/Desktop/Codex/Wispr/screenshot-onboarding.png", full_page=False)
    print("screenshot-onboarding.png saved")
    browser.close()
