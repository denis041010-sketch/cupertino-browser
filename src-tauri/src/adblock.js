const css = 'ins.adsbygoogle,[id^="google_ads"],[id^="div-gpt-ad"],[id^="yandex_rtb"],[id^="adfox_"],iframe[src*="doubleclick.net"],.ad-banner,.adsbox,ytd-ad-slot-renderer{display:none!important}';
addEventListener('DOMContentLoaded', () => {
  const sheet = new CSSStyleSheet(); sheet.replaceSync(css);
  document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
});
if (/(^|\.)youtube\.com$/.test(location.hostname)) setInterval(() => {
  const v = document.querySelector('.ad-showing video');
  if (v && isFinite(v.duration)) v.currentTime = v.duration;
  document.querySelector('.ytp-skip-ad-button, .ytp-ad-skip-button-modern')?.click();
}, 500);
