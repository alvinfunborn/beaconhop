// All copy is static. Only language and screenshot selection are enhanced;
// no analytics, third-party scripts, or network requests.
const translated = [...document.querySelectorAll('[data-en]')].map(element => ({
  element, zh: element.innerHTML, en: element.dataset.en,
}));
const picker = document.querySelector('#language');
function setLanguage(language) {
  const lang = language === 'en' ? 'en' : 'zh';
  document.documentElement.lang = lang === 'zh' ? 'zh-CN' : 'en';
  translated.forEach(({element, ...copy}) => { element.innerHTML = copy[lang]; });
  document.title = lang === 'zh' ? 'BeaconHop — 键盘上的窗口导航' : 'BeaconHop — Window navigation. On your keyboard.';
  document.querySelector('meta[name="description"]').content = lang === 'zh'
    ? '用字母提示在桌面、窗口、浏览器标签页和编辑器文件之间快速跳转。搭配 Screen Buoy，继续点击、滚动与拖拽。免费开源，支持 macOS 和 Windows。'
    : 'Keyboard navigation for desktops, windows, browser tabs and editor files. Continue into Screen Buoy to click, scroll and drag. Free and open source for macOS and Windows.';
  picker.value = lang;
}
let savedLanguage;
try { savedLanguage = localStorage.getItem('beaconhop-language'); } catch { /* Storage is optional. */ }
setLanguage(['zh', 'en'].includes(savedLanguage) ? savedLanguage : navigator.language.startsWith('zh') ? 'zh' : 'en');
picker.addEventListener('change', () => {
  setLanguage(picker.value);
  try { localStorage.setItem('beaconhop-language', picker.value); } catch { /* Storage is optional. */ }
});
// Toggle buttons work with Tab, Enter and Space without custom keyboard traps.
document.querySelectorAll('[data-view]').forEach(button => {
  button.addEventListener('click', () => {
    document.querySelectorAll('[data-view]').forEach(item => item.setAttribute('aria-pressed', String(item === button)));
    document.querySelectorAll('[data-panel]').forEach(panel => { panel.hidden = panel.dataset.panel !== button.dataset.view; });
  });
});
