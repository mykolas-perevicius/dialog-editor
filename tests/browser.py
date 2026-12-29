"""Run with Python Playwright against the served web build."""
import os
from shutil import which
from playwright.sync_api import expect, sync_playwright


def check_text_editing(page):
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


with sync_playwright() as playwright:
    browser = playwright.chromium.launch(executable_path=which("chromium"), headless=True)
    page = browser.new_page(viewport={"width": 1600, "height": 960})
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.goto(os.getenv("EDITOR_URL", "http://127.0.0.1:4173"))
    check_text_editing(page)
    assert not errors, errors
    browser.close()
