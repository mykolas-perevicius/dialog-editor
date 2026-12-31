"""Exercise findings, jump-to-edit, route limits and source downloads using taps."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from playwright.sync_api import expect
from engine import PHONE, URL, launch, sync_playwright


def tap(name):
    page.get_by_role("button", name=name, exact=True).tap()


def load(data):
    page.locator(".export-section textarea").last.fill(json.dumps(data))
    tap("Load")


def story_check():
    page.locator(".audit-toggle").tap()


with sync_playwright() as pw:
    browser = launch(pw)
    page = browser.new_page(**PHONE)
    page.set_default_timeout(8000)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.goto(URL)
    page.locator(".book").nth(1).tap()
    story_check()
    tap("Play every path")
    expect(page.locator(".coverage")).to_contain_text("Reached 3 of 3 endings")
    field = page.get_by_label("Step limit")
    field.fill("2")
    tap("Play every path")
    expect(page.locator(".coverage")).to_contain_text("checked 0 paths, more exist")
    expect(page.locator(".coverage")).to_contain_text("Reached 0 of 3 endings")
    field.fill("5")
    tap("Play every path")
    expect(page.locator(".coverage")).to_contain_text("checked 1 paths, more exist")
    tap("Replay route")
    for reply in ["Continue", "Borrow a day", "Continue", "Pay the debt"]:
        expect(page.locator(".guided")).to_have_text(reply)
        page.locator(".guided").tap()
    expect(page.locator("article")).to_contain_text("Paid in full")
    tap("Back to editor")
    page.locator(".sources summary").tap()
    for label, ext in [("Ink", "ink"), ("Twee", "twee")]:
        with TemporaryDirectory() as tmp:
            with page.expect_download() as result:
                tap("Export " + label)
            assert result.value.suggested_filename == "story." + ext
            path = Path(tmp) / ("story." + ext)
            result.value.save_as(path)
            source = path.read_text()
            assert "Borrow a day" in source
            if label == "Ink":
                assert "~ v_owes = true" in source and "v_pennies >= 1" in source
            else:
                assert ":: Start" in source and "[[Borrow a day->" in source
    data = json.loads(page.locator(".export-section textarea").first.input_value())
    data[0]["variables"]["unused"] = 1
    data[1]["choices"][0]["condition"] = "pennies > 80"
    data[1]["choices"][1]["target"] = "removed"
    data[3]["choices"][0]["effect"] = "missing += 1"
    load(data)
    story_check()
    findings = page.locator(".findings")
    for text in ["Condition never true", "Read before set", "Broken link", "Unreachable",
                 "Set but never read", "Dead end"]:
        expect(findings).to_contain_text(text)
    findings.get_by_text("Condition never true", exact=False).first.tap()
    card = page.locator(".node-card.selected")
    expect(card).to_be_in_viewport()
    expect(card.locator("strong")).to_have_text("The counter")
    page.get_by_label("Show if").first.fill("pennies >= 1")
    story_check()
    expect(findings).not_to_contain_text("Condition never true · option 1 · Borrow a day")
    data[0]["outputs"] = [data[0]["id"]]
    load(data)
    expect(findings).to_contain_text("Loop with no way out")
    assert page.evaluate("document.documentElement.scrollWidth") == 402
    assert not errors, errors
    browser.close()
