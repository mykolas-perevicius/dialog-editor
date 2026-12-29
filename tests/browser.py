"""Run with Python Playwright against the served web build."""
import json
import os
from pathlib import Path
from shutil import which
from playwright.sync_api import expect, sync_playwright


def check_text_editing(page):
    expect(page.locator(".app-shell")).to_have_count(1)
    cards = page.locator(".node-card")
    expect(cards).to_have_count(7)
    page.locator(".node-header").first.click()
    field = page.locator(".inspector textarea")
    field.fill("A line.")
    field.press("End")
    field.press("Backspace")
    expect(cards).to_have_count(7)
    expect(field).to_have_value("A line")
    field.press("Home")
    field.press("Delete")
    expect(cards).to_have_count(7)
    expect(field).to_have_value(" line")


def click(page, name):
    page.get_by_role("button", name=name, exact=True).click(timeout=4000)


def capture(page, name):
    if directory := os.getenv("SCREENSHOTS"):
        page.mouse.move(0, 0)
        page.screenshot(path=Path(directory) / f"{name}.png")


def check_history(page):
    field = page.locator(".inspector textarea")
    field.press("Control+z")
    expect(field).to_have_value("A line")
    field.press("Control+Shift+z")
    expect(field).to_have_value(" line")
    click(page, "Undo")
    expect(field).to_have_value("A line")
    click(page, "Redo")
    expect(field).to_have_value(" line")
    field.fill("An adventurer approaches the village elder.")
    click(page, "Frame All")
    export = page.locator(".export-section textarea").first
    saved = export.input_value()
    box = page.locator(".node-header").first.bounding_box()
    x, y = box["x"] + 30, box["y"] + 10
    page.mouse.move(x, y)
    page.mouse.down()
    page.mouse.move(x + 20, y + 150, steps=8)
    page.mouse.up()
    expect(export).not_to_have_value(saved)
    click(page, "Undo")
    expect(export).to_have_value(saved)
    capture(page, "editor")
    page.reload()
    expect(export).to_have_value(saved)
    expect(page.locator(".save-status")).to_contain_text("Restored")
    expect(page.get_by_role("button", name="Undo")).to_be_disabled()


def check_connections(page):
    click(page, "Frame All")
    export = page.locator(".export-section textarea").first
    initial = export.input_value()
    page.locator(".node-header").nth(2).click()
    page.locator(".inspector button.ghost").click()
    page.locator(".inspector-choice-row input:first-of-type").last.fill("Leave the village.")
    page.locator(".choice-row button").last.click()
    page.locator(".node-header").last.click()
    current = json.loads(export.input_value())
    assert current[2]["choices"][-1]["target"] == current[-1]["id"]
    for _ in range(3):
        click(page, "Undo")
    expect(export).to_have_value(initial)
    for _ in range(3):
        click(page, "Redo")
    assert json.loads(export.input_value()) == current
    page.locator(".node-header").nth(2).click()
    click(page, "Duplicate")
    expect(page.locator(".node-card")).to_have_count(8)
    click(page, "Delete")
    assert json.loads(export.input_value()) == current
    for _ in range(5):
        click(page, "Undo")
    expect(export).to_have_value(initial)


def check_play(page):
    click(page, "Play")
    for label, reply in [
        ("Tell me about the whispers.", "Ask About Whispers"),
        ("I come in peace.", "Peaceful Reply"),
        ("I only seek supplies.", "Request Supplies"),
    ]:
        click(page, "Continue")
        click(page, "Continue")
        expect(page.locator("article")).to_contain_text("How to respond")
        capture(page, "choices")
        click(page, label)
        expect(page.locator("article")).to_contain_text(reply)
        click(page, "Continue")
        expect(page.locator(".finish").first).to_have_text("End of dialogue")
        click(page, "Restart")
    click(page, "Back to editor")


def check_import_and_reset(page):
    export, entry = page.locator(".export-section textarea").all()
    saved = export.input_value()
    entry.fill("invalid")
    click(page, "Load")
    expect(page.get_by_role("alert")).to_contain_text("Could not load")
    expect(export).to_have_value(saved)
    graph = json.loads(saved)
    graph[2]["choices"][0]["target"] = None
    entry.fill(json.dumps(graph))
    click(page, "Load")
    click(page, "Play")
    click(page, "Continue")
    click(page, "Continue")
    expect(page.locator(".checks")).to_contain_text("Unreachable · Peaceful Reply")
    expect(page.locator(".checks")).to_contain_text("Dead end")
    capture(page, "checks")
    click(page, "Back to editor")
    click(page, "Undo")
    expect(export).to_have_value(saved)
    page.once("dialog", lambda dialog: dialog.dismiss())
    click(page, "Start fresh")
    expect(export).to_have_value(saved)
    page.on("dialog", lambda dialog: dialog.accept())
    click(page, "Start fresh")
    expect(export).to_have_value("[]")
    click(page, "Undo")
    expect(export).to_have_value(saved)
    click(page, "Redo")
    page.reload()
    expect(export).to_have_value("[]")
    click(page, "Play")
    expect(page.locator(".checks")).to_contain_text("No Start node")


def check_storage(page):
    key = "dialog-editor.draft.v1"
    status = page.locator(".save-status")
    page.evaluate("key => localStorage.setItem(key, 'damaged')", key)
    page.reload()
    expect(status).to_contain_text("Unreadable")
    click(page, "Dialog")
    expect(page.locator(".node-card")).to_have_count(8)
    assert page.evaluate("key => localStorage.getItem(key)", key) == "damaged"
    click(page, "Start fresh")
    expect(status).to_contain_text("Saved")
    second = page.context.new_page()
    second.goto(page.url)
    expect(second.locator(".save-status")).to_contain_text("Restored")
    click(page, "Start")
    expect(status).to_contain_text("Saved")
    click(second, "End")
    expect(second.locator(".save-status")).to_contain_text("changed elsewhere")
    second.close()
    page.reload()
    expect(page.locator(".node-kind")).to_have_text("Start")
    page.evaluate("() => { Storage.prototype.setItem = () => {throw new Error('quota')} }")
    click(page, "Dialog")
    expect(status).to_contain_text("Not saved")
    expect(page.locator(".node-card")).to_have_count(2)
    page.reload()
    expect(page.locator(".node-card")).to_have_count(1)


with sync_playwright() as playwright:
    browser = playwright.chromium.launch(executable_path=which("chromium"), headless=True)
    context = browser.new_context(viewport={"width": 1600, "height": 960})
    page = context.new_page()
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.goto(os.getenv("EDITOR_URL", "http://127.0.0.1:4173"))
    check_text_editing(page)
    check_history(page)
    check_connections(page)
    check_play(page)
    check_import_and_reset(page)
    check_storage(page)
    assert not errors, errors
    browser.close()
