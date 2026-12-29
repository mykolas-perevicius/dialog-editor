"""Exercise real inspector events, bounded history and conflicting tab saves."""
import json
import os
from shutil import which
from playwright.sync_api import expect, sync_playwright

URL = os.getenv("EDITOR_URL", "http://127.0.0.1:4185")


def graph(page):
    return json.loads(page.locator(".export-section textarea").first.input_value())


def edit(page, text):
    page.locator(".node-header").first.click()
    page.locator(".inspector textarea").fill(text)


def sample(page, session):
    session.send("HeapProfiler.collectGarbage")
    wasm = page.evaluate("window.__dx_mainWasm.memory.buffer.byteLength")
    heap = session.send("Runtime.getHeapUsage")["usedSize"]
    print(f"WASM {wasm} bytes, JS heap {heap} bytes", flush=True)
    return wasm, heap


with sync_playwright() as pw:
    browser = pw.chromium.launch(headless=True, executable_path=which("chromium"))
    context = browser.new_context(viewport={"width": 1600, "height": 960})
    page = context.new_page()
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.goto(URL)
    edit(page, "Opening")
    session = context.new_cdp_session(page)
    readings = []
    for batch in range(6):
        page.locator(".inspector textarea").evaluate("""async (field, batch) => {
            for(let i=1;i<=500;i++){
                field.value = "Draft " + (batch*500+i) + " — " + "a".repeat(512);
                field.dispatchEvent(new InputEvent('input',{bubbles:true}));
                await Promise.resolve();
                if(i%20===0) await new Promise(requestAnimationFrame);
            }
        }""", batch)
        assert graph(page)[0]["text"].startswith(f"Draft {(batch + 1) * 500} —")
        readings.append(sample(page, session))
    for _ in range(100):
        page.keyboard.press("Control+z")
    expect(page.get_by_role("button", name="Undo")).to_be_disabled()
    assert graph(page)[0]["text"].startswith("Draft 2900 —")
    for _ in range(50):
        page.keyboard.press("Control+Shift+z")
    saved = graph(page)
    assert saved[0]["text"].startswith("Draft 2950 —")
    page.reload()
    expect(page.locator(".node-card")).to_have_count(7)
    assert graph(page) == saved
    other = context.new_page()
    other.goto(URL)
    expect(other.locator(".node-card")).to_have_count(7)
    edit(page, "First tab")
    edit(other, "Second tab")
    expect(other.locator(".save-status")).to_contain_text("changed elsewhere")
    for tab, text in [(page, "First tab"), (other, "Second tab")]:
        tab.reload()
        expect(tab.locator(".node-card")).to_have_count(7)
        assert graph(tab)[0]["text"] == text, "Reload lost " + text
    other.on("dialog", lambda dialog: dialog.accept())
    other.get_by_role("button", name="Load browser draft").click()
    assert graph(other)[0]["text"] == "First tab"
    edit(page, "First tab revision")
    edit(other, "Keep this version")
    other.get_by_role("button", name="Keep this tab").click()
    third = context.new_page()
    third.goto(URL)
    expect(third.locator(".node-card")).to_have_count(7)
    assert graph(third)[0]["text"] == "Keep this version"
    assert not errors, errors
    for start, finish in zip(readings[1], readings[-1]):
        assert finish - start < 4 * 1024 * 1024, readings
    browser.close()
