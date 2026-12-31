"""Authoring, route checks and persistence of the stand-alone player."""
import base64
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory
from playwright.sync_api import expect
from engine import PHONE, URL, launch, sync_playwright


def tap(name):
    page.get_by_role("button", name=name, exact=True).tap(timeout=8000)


def shot(name):
    if folder := os.getenv("SCREENSHOTS"):
        page.screenshot(path=Path(folder) / f"{name}.png")


def graph():
    return json.loads(page.locator(".export-section textarea").first.input_value())


with sync_playwright() as pw:
    browser = launch(pw)
    page = browser.new_page(**PHONE)
    page.set_default_timeout(9000)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.goto(URL)
    expect(page.locator(".book")).to_have_count(3)
    page.locator(".book").nth(1).tap()
    tap("Check paths")
    expect(page.locator(".report")).to_contain_text("Paid in full")
    expect(page.locator(".report")).to_contain_text("Borrow a day")
    expect(page.locator(".report")).to_contain_text("3 endings")
    shot("paths")
    tap("Back to editor")
    search = page.get_by_role("searchbox")
    search.fill("always stand")
    page.locator(".search-results li").first.tap()
    expect(page.locator(".inspector input").first).to_have_value("The next morning")
    search.fill("borrow a day")
    page.locator(".search-results li").first.tap()
    expect(page.locator(".inspector input").first).to_have_value("The counter")
    page.locator(".cast summary").tap()
    page.get_by_label("Speaker colour").fill("#ab6543")
    pixel = base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=")
    page.get_by_label("Portrait", exact=True).set_input_files({
        "name": "portrait.png", "mimeType": "image/png", "buffer": pixel,
    })
    expect(page.locator(".cast img")).to_have_count(1)
    assert graph()[0]["cast"]["Ivo"]["color"] == "#ab6543"
    assert page.locator(".node-speaker img").count() >= 2
    data = graph()
    for node in data:
        node["position"] = dict(x=0, y=0)
    data[1]["choices"][1]["condition"] = "pennies > 10"
    page.locator(".export-section textarea").last.fill(json.dumps(data))
    tap("Load")
    tap("Arrange")
    assert len({tuple(n["position"].values()) for n in graph()}) == len(data)
    tap("Undo")
    assert graph() == data
    tap("Redo")
    tap("Check paths")
    expect(page.locator(".report section").last).to_contain_text("Buy a pear")
    expect(page.locator(".report")).to_contain_text("Unreachable")
    tap("Back to editor")
    with TemporaryDirectory() as tmp:
        with page.expect_download() as download:
            tap("Export playable story")
        path = Path(tmp) / "story.html"
        download.value.save_as(path)
        html = path.read_text()
    # Give the exact download a storage origin without any external server.
    player_url = URL + "/private-test-story.html"
    page.route(player_url, lambda route: route.fulfill(content_type="text/html; charset=utf-8", body=html))
    page.goto(player_url)
    tap("Continue")
    expect(page.locator("h1 img")).to_have_count(1)
    tap("Borrow a day")
    tap("Paper")
    page.reload()
    expect(page.locator("#chapter")).to_have_text("A loan")
    expect(page.locator("#vars")).to_contain_text("owes = true")
    expect(page.locator("body")).to_have_attribute("data-theme", "paper")
    tap("Continue")
    tap("Pay the debt")
    tap("Restart")
    page.reload()
    expect(page.locator("#vars")).to_contain_text("owes = false")
    assert not errors, errors
    browser.close()
