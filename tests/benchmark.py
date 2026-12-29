"""Time JSON import, a pointer drag with commit, and undo through DOM updates."""
from engine import open_editor, launch, sync_playwright, URL, PHONE
from statistics import median

with sync_playwright() as pw:
    browser = launch(pw)
    page = browser.new_page(**PHONE)
    open_editor(page)
    page.locator(".app-shell").wait_for(state="attached")
    samples = page.evaluate("""async () => {
      const list=Array.from({length:1000},(_,i)=>({id:String(i),title:'Scene '+i,
        text:'There was one more letter on the mat. It was addressed to the sea.',
        kind:i===0?'Start':i===999?'End':'Dialog',
        outputs:i<999?[String(i+1)]:[],position:{x:200+(i%32)*330,y:80+Math.floor(i/32)*260}}));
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
    browser.close()
