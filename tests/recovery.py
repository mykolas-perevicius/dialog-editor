from engine import PHONE, URL, launch, sync_playwright
from playwright.sync_api import expect

with sync_playwright() as pw:
    browser = launch(pw)
    page = browser.new_page(**PHONE)
    page.goto(URL)
    page.evaluate("""() => {
        localStorage.setItem("dialog-editor.draft.v1", "broken");
        sessionStorage.setItem("dialog-editor.tab.v1", JSON.stringify([
            {id:"safe",kind:"Start",title:"Only copy",text:"My last line",position:{x:0,y:0}}
        ]));
    }""")
    page.reload()
    expect(page.locator(".node-preview").first).to_have_text("My last line", timeout=2500)
    questions = []

    def answer(dialog):
        questions.append(dialog.message)
        if len(questions) == 1:
            dialog.accept()
        else:
            dialog.dismiss()

    page.on("dialog", answer)
    page.get_by_role("button", name="Start fresh").tap()
    assert len(questions) == 2 and "recovery" in questions[1].lower(), questions
    page.reload()
    expect(page.locator(".node-preview").first).to_have_text("My last line")
    browser.close()
