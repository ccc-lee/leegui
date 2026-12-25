// Loaded from the assets directory. `leeCall` is injected by Lee (GUI.leeCallScript) before this runs.
const $ = (id) => document.getElementById(id);
async function nextNote() { $('note').textContent = await leeCall('note'); }
async function listFiles() {
  const names = (await leeCall('files')).split('\n').filter(s => s);
  $('files').replaceChildren(...names.map(n => { const li = document.createElement('li'); li.textContent = n; return li; }));
}
$('next').onclick = nextNote;
nextNote();
listFiles();
