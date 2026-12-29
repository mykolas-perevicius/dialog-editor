import os
from playwright.sync_api import sync_playwright

ENGINE = os.environ.get("ENGINE", "chromium")
URL = os.getenv("EDITOR_URL", "http://127.0.0.1:4185")
PHONE = dict(viewport={"width":402,"height":874}, has_touch=True)
if ENGINE != "firefox":
    PHONE["is_mobile"] = True


def launch(pw):
    path = os.getenv("CHROMIUM_PATH") if ENGINE == "chromium" else None
    return getattr(pw, ENGINE).launch(headless=True, executable_path=path)
