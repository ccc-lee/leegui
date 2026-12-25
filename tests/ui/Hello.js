// The counter and the greeting.
const $ = (id) => document.getElementById(id);
const click = async (id) => { $(id).click(); await leeguiSleep(120); };
await leeguiSleep(300);
for (let i = 0; i < 3; i++) await click('inc');
await click('dec');
const count = $('count').textContent;
$('name').value = '世界 <Lee>'; await click('greet');
leeguiTestDone(`count ${count}, ${$('msg').textContent}`);
