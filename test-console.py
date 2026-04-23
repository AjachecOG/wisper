from playwright.sync_api import sync_playwright

logs = []
errors = []

mock_invoke = """
window.__TAURI_INTERNALS__ = {
  metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
  transformCallback: (cb) => Math.floor(Math.random() * 1e9),
  invoke: async (cmd, args) => {
    console.log('INVOKE', cmd, JSON.stringify(args || {}));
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
      summary: 'x', recommendedAction: 'y'
    };
    if (cmd === 'check_model_downloaded') return false;
    if (cmd === 'save_settings') return args.settings;
    if (cmd === 'complete_onboarding') return { ...args, onboardingCompleted: true };
    return null;
  }
};
window.__TAURI__ = { core: { invoke: window.__TAURI_INTERNALS__.invoke } };
"""

with sync_playwright() as p:
    browser = p.chromium.launch(headless=True)
    context = browser.new_context()
    context.add_init_script(mock_invoke)
    page = context.new_page()
    page.on("console", lambda msg: logs.append(f"[{msg.type}] {msg.text}"))
    page.on("pageerror", lambda err: errors.append(str(err)))
    page.goto("http://localhost:1420", wait_until="load", timeout=10000)
    page.wait_for_timeout(1500)

    print("=== PAGE ERRORS ===")
    for err in errors:
        print(err)

    print("=== BACKDROP ===")
    state = page.evaluate("""() => ({
      hidden: document.getElementById('onboarding-backdrop').classList.contains('hidden'),
      display: getComputedStyle(document.getElementById('onboarding-backdrop')).display,
      pointerEvents: getComputedStyle(document.getElementById('onboarding-backdrop')).pointerEvents,
    })""")
    print(state)

    print("=== CLICK engine-local ===")
    try:
        page.locator("#engine-local").click(force=True, timeout=2000)
        print("clicked OK")
    except Exception as e:
        print(f"click failed: {e}")

    print("=== CLICK nav general ===")
    try:
        page.locator('[data-section=\"general\"]').click(force=True, timeout=2000)
        print("clicked OK")
    except Exception as e:
        print(f"click failed: {e}")

    page.wait_for_timeout(500)
    print("=== LAST LOGS ===")
    for log in logs[-25:]:
        print(log)

    browser.close()
