"""Time JSON import, a pointer drag with commit, and undo through DOM updates."""
from engine import open_editor, launch, sync_playwright, URL, PHONE
from statistics import median

with sync_playwright() as pw:
    browser = launch(pw)
    page = browser.new_page(**PHONE)
    open_editor(page)
    page.locator(".app-shell").wait_for(state="attached")
    samples = page.evaluate("""async () => {
      const list=Array.from({length:2000},(_,i)=>({id:String(i),title:'Scene '+i,
        text:'There was one more letter on the mat. It was addressed to the sea.',
        kind:i===0?'Start':i===1999?'End':'Dialog',
        outputs:i<1999?[String(i+1)]:[],position:{x:200+(i%32)*330,y:80+Math.floor(i/32)*260}}));
      const input=document.querySelector('.export-section textarea:not([readonly])');
      const wait=async test=>{
        const start=performance.now();
        while(!test()){
          if(performance.now()-start>5000)throw Error('Missing update: '+test);
          await new Promise(r=>setTimeout(r,0));
        }
        document.body.getBoundingClientRect();
      };
      const result=[];
      for(let trial=0;trial<5;trial++){
        list[0].title='Benchmark '+trial;
        input.value=JSON.stringify(list);
        input.dispatchEvent(new InputEvent('input',{bubbles:true}));
        await new Promise(requestAnimationFrame);
        const t=performance.now();
        document.querySelector('.export-section button:last-of-type').click();
        await wait(()=>document.querySelector('.node-header strong')?.textContent===list[0].title);
        const loaded=performance.now()-t;
        const card=document.querySelector('.node-card');
        const pointer=(type,x)=>card.dispatchEvent(new PointerEvent(type,{pointerType:'touch',bubbles:true,button:0,clientX:x,clientY:100}));
        await new Promise(requestAnimationFrame);
        const a=performance.now();
        pointer('pointerdown',60);pointer('pointermove',90);pointer('pointerup',90);
        await wait(()=>card.style.left!=='200px' && JSON.parse(localStorage.getItem("dialog-editor.draft.v1"))[0].position.x!==200);
        const dragged=performance.now()-a;
        await new Promise(requestAnimationFrame);
        const b=performance.now();
        document.querySelector('[title="Ctrl+Z"]').click();
        await wait(()=>card.style.left==='200px');
        result.push([loaded,dragged,performance.now()-b]);
      }
      return result;
    }""")
    print("Load, drag, undo (ms)", samples, "median", list(map(median,zip(*samples))))
    reports = page.evaluate("""async () => {
        const timings=[];
        for(let i=0;i<5;i++){
            const start=performance.now();
            document.querySelector('.studio-tools button:last-child').click();
            while(!document.querySelector('.coverage')) {
                if(performance.now()-start>5000)throw Error('Missing path report');
                await new Promise(r=>setTimeout(r,0));
            }
            const text=document.querySelector('.coverage').innerText;
            if(!text.includes('2000 steps') || !text.includes('Reached 1 of 1'))throw Error(text);
            timings.push(performance.now()-start);
            document.querySelector('.report header button').click();
            await new Promise(requestAnimationFrame);
        }
        return timings;
    }""")
    print("2000 nodes, automatic play through laid-out report (ms)", reports, "median", median(reports))
    page.evaluate("""async () => {
        const input=document.querySelector('.export-section textarea:not([readonly])');
        const tree=Array.from({length:2000},(_,i)=>({id:String(i),title:'Tree '+i,
          text:'Left or right?', kind:i===0?'Start':i>=1000?'End':'Dialog',
          outputs:i===0?["1"]:i<1000?[String(2*i),String(2*i+1)]:[],
          position:{x:200+(i%32)*330,y:80+Math.floor(i/32)*260}}));
        input.value=JSON.stringify(tree);
        input.dispatchEvent(new InputEvent('input',{bubbles:true}));
        await new Promise(requestAnimationFrame);
        document.querySelector('.export-section button:last-of-type').click();
    }""")
    page.locator(".node-header strong").first.wait_for()
    page.wait_for_function("document.querySelector('.node-header strong')?.textContent === 'Tree 0'")
    tree_reports = page.evaluate("""async () => {
        const timings=[];
        for(let i=0;i<5;i++){
            const start=performance.now();
            document.querySelector('.studio-tools button:last-child').click();
            while(!document.querySelector('.coverage')) {
                if(performance.now()-start>5000)throw Error('Missing tree report');
                await new Promise(r=>setTimeout(r,0));
            }
            const text=document.querySelector('.coverage').innerText;
            if(!text.includes('2000 steps') || !text.includes('Reached 1000 of 1000'))throw Error(text);
            timings.push(performance.now()-start);
            if(i<4) {
                document.querySelector('.report header button').click();
                await new Promise(requestAnimationFrame);
            }
        }
        return timings;
    }""")
    print("Tree with 1000 endings, automatic play (ms)", tree_reports, "median", median(tree_reports))
    page.get_by_role("button", name="Next", exact=True).tap()
    page.get_by_text("Tree 1020", exact=True).wait_for()
    browser.close()
