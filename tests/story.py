"""End-to-end writer workflow. See README for EDITOR_URL and SCREENSHOTS."""
import json
import os
import re
from pathlib import Path
from engine import ENGINE, PHONE, URL, launch, open_editor
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright



def button(page, text):
    return page.get_by_role("button", name=text, exact=True)


def shot(page, name):
    if directory := os.getenv("SCREENSHOTS"):
        page.screenshot(path=Path(directory) / f"{name}.png")


def rules_and_export(page, browser):
    page.locator(".variables:not(.twee):not(.sources) summary").click()
    for key, value in [("coins", "3"), ("hasMap", "false")]:
        page.get_by_label("Variable name").fill(key)
        page.get_by_label("Initial value").fill(value)
        button(page, "Set variable").click()
    button(page, "Frame All").click()
    page.locator(".node-header").nth(2).click()
    page.locator(".inspector input").first.fill("A map of the woods")
    page.locator(".inspector input").nth(1).fill("Elder Mira")
    rows = page.locator(".inspector-choice-row")
    rows.nth(0).locator("input").first.fill("Buy a map · 2 coins")
    rows.nth(0).get_by_label("Show if").fill("coins >= 2, hasMap == false")
    rows.nth(0).get_by_label("On choice").fill("coins -= 2, hasMap = true")
    rows.nth(1).get_by_label("Show if").fill("hasMap == true")
    page.locator(".inspector textarea").fill("The forest paths shift after sunset. Will you take a map?")
    rows.nth(2).locator("input").first.fill("I’ll follow the river instead.")
    page.locator(".node-header").nth(3).click()
    page.locator(".inspector textarea").fill("Keep the map dry. The ink runs in the rain.")
    page.reload()
    button(page, "Frame All").click()
    page.locator(".node-header").nth(2).click()
    page.locator(".inspector-choice-editor").evaluate("el => el.scrollIntoView({block:'start'})")
    page.mouse.move(0, 0)
    shot(page,"writer")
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


def graph(page):
    return json.loads(page.locator(".export-section textarea").first.input_value())


def group_and_twee(page):
    button(page, "Frame All").click()
    cards = page.locator(".node-header")
    cards.nth(1).click()
    cards.nth(2).click(modifiers=["Shift"])
    expect(page.locator(".node-card.selected")).to_have_count(2)
    before = graph(page)
    box = cards.nth(1).bounding_box()
    x, y = box["x"] + 15, box["y"] + 2
    page.mouse.move(x, y)
    page.mouse.down()
    page.mouse.move(x + 20, y + 44, steps=10)
    page.mouse.up()
    after = graph(page)
    assert [i for i, pair in enumerate(zip(before, after)) if pair[0] != pair[1]] == [1, 2]
    button(page, "Undo").click()
    assert graph(page) == before
    button(page, "Copy 2").click()
    copies = graph(page)
    assert copies[-2]["outputs"] == [copies[-1]["id"]]
    button(page, "Delete 2").click()
    assert graph(page) == before
    button(page, "Undo").click()
    assert graph(page) == copies
    button(page, "Undo").click()
    assert graph(page) == before
    page.locator(".twee summary").click()
    page.locator(".twee input").set_input_files({
        "name": "harbor.twee", "mimeType": "text/plain",
        "buffer": b":: Start [dock]\nA ferry arrives.\n[[Board->Bay]]\n<<set $x>>\n:: Bay\nHome."
    })
    expect(page.locator(".twee textarea")).to_have_value(re.compile("ferry"))
    button(page, "Preview import").click()
    expect(page.locator(".twee")).to_contain_text("Line 4")
    assert graph(page) == before
    button(page, "Replace draft with Twee").click()
    assert len(graph(page)) == 3
    button(page, "Play").click()
    button(page, "Continue").click()
    button(page, "Board").click()
    expect(page.locator("article")).to_contain_text("Home.")
    button(page, "Back to editor").click()
    button(page, "Undo").click()
    assert graph(page) == before


def swipe(page, x, y, dx, dy):
    if ENGINE != "chromium":
        # Playwright exposes native taps but no cross-engine touchscreen swipe API.
        page.evaluate("""([x,y,dx,dy])=>{
            const el=document.elementFromPoint(x,y);
            for(let i=0;i<=12;i++) el.dispatchEvent(new PointerEvent(
                i===0?"pointerdown":i===12?"pointerup":"pointermove",
                {pointerType:"touch",pointerId:1,bubbles:true,button:0,buttons:i===12?0:1,
                 clientX:x+dx*i/12,clientY:y+dy*i/12}));
        }""",[x,y,dx,dy])
        return
    cdp = page.context.new_cdp_session(page)
    for i in range(12):
        cdp.send("Input.dispatchTouchEvent", {
            "type": "touchStart" if i == 0 else "touchMove",
            "touchPoints": [{"x": x + dx*i/11, "y": y + dy*i/11}],
        })
    cdp.send("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
    cdp.detach()
    # Allow Chromium to finish its touch fling before a separate tap.
    page.wait_for_timeout(400)


def phone_edit(browser):
    page = browser.new_page(**PHONE)
    page.set_default_timeout(10000)
    open_editor(page)
    cards = page.locator(".node-header")
    cards.first.tap()
    page.locator(".inspector textarea").fill("The last ferry is leaving.")
    expect(page.locator(".node-preview").first).to_have_text("The last ferry is leaving.")
    assert page.evaluate("document.documentElement.scrollWidth") == 402
    page.locator(".jump").select_option(label="Greeting")
    expect(page.locator(".inspector input").first).to_have_value("Greeting")
    shot(page, "touch")
    button(page, "Fit story").tap()
    button(page, "Multi-select").tap()
    cards.nth(2).tap()
    expect(page.locator(".node-card.selected")).to_have_count(2)
    box = cards.nth(1).bounding_box()
    before = graph(page)
    swipe(page, box["x"]+15, box["y"]+3, 15, 60)
    page.wait_for_function("document.querySelectorAll('.node-card.selected').length === 2")
    after = graph(page)
    assert after[1] != before[1] and after[2] != before[2]
    button(page, "Undo").tap()
    assert graph(page) == before
    button(page, "Copy 2").tap()
    button(page, "Delete 2").tap()
    assert graph(page) == before
    button(page, "Zoom in").tap()
    button(page, "Selecting · 0").tap()
    page.locator(".jump").select_option(label="How to respond")
    choice = page.get_by_label("Destination").first
    choice.select_option(label="Farewell")
    assert graph(page)[2]["choices"][0]["target"] == before[-1]["id"]
    button(page,"Undo").tap()
    assert graph(page)==before
    page.reload()
    expect(page.locator(".node-preview").first).to_have_text("The last ferry is leaving.")
    page.close()


with sync_playwright() as pw:
    browser = launch(pw)
    page = browser.new_page(**PHONE)
    page.set_default_timeout(10000)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    open_editor(page)
    rules_and_export(page, browser)
    group_and_twee(page)
    phone_edit(browser)
    assert not errors, errors
    browser.close()
