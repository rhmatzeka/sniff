const galat = document.getElementById('galat');

function tampilGalat(t) {
  galat.textContent = t;
  galat.hidden = false;
}

document.getElementById('cek').addEventListener('click', async () => {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  if (!tab || !/^https?:/i.test(tab.url || '')) {
    tampilGalat('Halaman ini tidak bisa dicek. Buka halaman chat agent-nya dulu.');
    return;
  }
  try {
    await chrome.scripting.executeScript({ target: { tabId: tab.id }, files: ['balasan.js', 'uji.js'] });
    window.close();
  } catch {
    tampilGalat('Halaman ini tidak bisa dicek. Buka halaman chat agent-nya dulu.');
  }
});
