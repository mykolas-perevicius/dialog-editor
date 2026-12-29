"""End-to-end writer workflow. See README for EDITOR_URL and SCREENSHOTS."""
import json
import os
from pathlib import Path
from shutil import which
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright

URL = os.getenv("EDITOR_URL", "http://127.0.0.1:4185")
PHONE = dict(viewport={"width": 402, "height": 874}, has_touch=True, is_mobile=True)


def button(page, text):
    return page.get_by_role("button", name=text, exact=True)


def shot(page, name):
    if directory := os.getenv("SCREENSHOTS"):
        page.screenshot(path=Path(directory) / f"{name}.png")


def rules_and_export(page, browser):
    page.locator(".variables summary").click()
    for key, value in [("coins", "3"), ("hasMap", "false")]:
        page.get_by_label("Variable name").fill(key)
        page.get_by_label("Initial value").fill(value)
        button(page, "Set variable").click()
    button(page, "Frame All").click()
    page.locator(".node-header").nth(2).click()
    rows = page.locator(".inspector-choice-row")
    rows.nth(0).locator("input").first.fill("Buy a map · 2 coins")
    rows.nth(0).get_by_label("Show if").fill("coins >= 2, hasMap == false")
    rows.nth(0).get_by_label("On choice").fill("coins -= 2, hasMap = true")
    rows.nth(1).get_by_label("Show if").fill("hasMap == true")
    page.locator(".inspector textarea").fill("The forest paths shift after sunset. Will you take a map?")
    page.reload()
    button(page, "Play").click()
    for _ in range(2):
        button(page, "Continue").click()
    expect(page.locator("article button")).to_have_count(2)
    button(page, "Buy a map · 2 coins").click()
    expect(page.locator(".live-values")).to_contain_text("coins = 1")
    expect(page.locator(".live-values")).to_contain_text("hasMap = true")
    button(page, "Restart").click()
    expect(page.locator(".live-values")).to_contain_text("coins = 3")
    button(page, "Back to editor").click()
    with TemporaryDirectory() as tmp:
        with page.expect_download() as result:
            button(page, "Export playable story").click()
        path = Path(tmp) / "story.html"
        result.value.save_as(path)
        offline = browser.new_context(**PHONE, offline=True)
        friend = offline.new_page()
        requests = []
        friend.on("request", lambda request: requests.append(request.url))
        # Load the downloaded bytes directly in a network-disabled page.
        friend.set_content(path.read_text(encoding="utf-8"))
        for _ in range(2):
            button(friend, "Continue").tap()
        expect(friend.locator("#choices button")).to_have_count(2)
        shot(friend, "offline")
        button(friend, "Buy a map · 2 coins").tap()
        expect(friend.locator("#vars")).to_contain_text("hasMap = true")
        expect(friend.locator("#vars")).to_contain_text("coins = 1")
        button(friend, "Continue").tap()
        expect(friend.locator("#choices")).to_have_text("End of dialogue")
        button(friend, "Restart").tap()
        expect(friend.locator("#vars")).to_contain_text("coins = 3")
        assert requests == [], requests
        offline.close()


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which("chromium"), headless=True)
    page = browser.new_page(viewport={"width": 1600, "height": 960})
    page.set_default_timeout(5000)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.goto(URL)
    rules_and_export(page, browser)
    assert not errors, errors
    browser.close()
