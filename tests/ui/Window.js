// Widths only: the title bar's height and a small screen can change the height. Resize the window from Lee and watch the page follow; set the title; close from Lee.
const $ = (id) => document.getElementById(id);
const click = async (sel) => { document.querySelector(sel).click(); await leeguiSleep(400); };
await leeguiSleep(300);
await click('[data-size="640x480"]');
const small = `width ${innerWidth}, height ok ${innerHeight > 400 && innerHeight <= 480} (${$('log').textContent})`;
await click('[data-size="800x600"]');
const big = `width ${innerWidth}`;
$('title').value = 'Lee was here'; await click('#setTitle');
const title = $('log').textContent;
leeguiTestDone(`${small}, ${big}, ${title}`);
