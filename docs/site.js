import {resolveLanguage,readPreference,savePreference} from './language.js';

const [languages,english]=await Promise.all([
  fetch(new URL('./languages.json',import.meta.url)).then(r=>{if(!r.ok)throw Error('Language registry unavailable');return r.json();}),
  fetch(new URL('./locales/en.json',import.meta.url)).then(r=>{if(!r.ok)throw Error('English catalog unavailable');return r.json();}),
]);
const catalogs=new Map([['en',english]]);
const picker=document.querySelector('#language');
const preferenceKey='beaconhop.website.language.v1';
let preference=readPreference(()=>localStorage.getItem(preferenceKey),languages);
let revision=0;
picker.replaceChildren(...['auto',...languages.map(l=>l.code)].map(code=>{
  const option=document.createElement('option');option.value=code;
  option.textContent=code==='auto'?'Follow browser':languages.find(l=>l.code===code).label;
  return option;
}));
async function renderLanguage(){
  const current=++revision;
  let code=resolveLanguage(preference,navigator.languages?.length?navigator.languages:[navigator.language],languages);
  if(!catalogs.has(code)){
    try{const response=await fetch(new URL(`./locales/${code}.json`,import.meta.url));if(!response.ok)throw Error(`Missing catalog ${code}`);catalogs.set(code,await response.json());}
    catch(error){console.error(error);code='en';}
  }
  if(current!==revision)return;
  const copy=catalogs.get(code);const info=languages.find(l=>l.code===code);
  document.documentElement.lang=info.htmlLang;document.documentElement.dir=info.direction;
  document.querySelectorAll('[data-i18n]').forEach(el=>{
    const value=copy[el.dataset.i18n]??english[el.dataset.i18n];
    if(value!==undefined)el.innerHTML=value; // Trusted, checked-in catalogs only.
  });
  for(const attr of ['alt','aria-label','content'])document.querySelectorAll(`[data-i18n-${attr}]`).forEach(el=>{
    const key=el.getAttribute(`data-i18n-${attr}`);const value=copy[key]??english[key];
    if(value!==undefined)el.setAttribute(attr,value);
  });
  picker.options[0].textContent=copy['language.auto'];
  picker.setAttribute('aria-label',copy['language.label']??'Language');
  picker.value=preference;
}
picker.addEventListener('change',()=>{preference=picker.value;savePreference(v=>localStorage.setItem(preferenceKey,v),preference);renderLanguage();});
window.addEventListener('languagechange',()=>{if(preference==='auto')renderLanguage();});

document.querySelectorAll('[data-view]').forEach(button=>button.addEventListener('click',()=>{
  document.querySelectorAll('[data-view]').forEach(item=>item.setAttribute('aria-pressed',String(item===button)));
  document.querySelectorAll('[data-panel]').forEach(panel=>{panel.hidden=panel.dataset.panel!==button.dataset.view;});
}));
const walkthrough=document.querySelector('.handoff-walkthrough');
function handoff(step){
  walkthrough.dataset.step=String(step);
  const address=new URL(location.href);address.searchParams.set('handoff',String(step));
  history.replaceState(null,'',address);
  walkthrough.querySelectorAll('[data-handoff-step]').forEach(button=>button.setAttribute('aria-pressed',String(Number(button.dataset.handoffStep)===step)));
  walkthrough.querySelectorAll('[data-handoff-caption]').forEach(caption=>{caption.hidden=Number(caption.dataset.handoffCaption)!==step;});
}
if(walkthrough){
  const initial=Number(new URL(location.href).searchParams.get('handoff'));
  handoff([0,1,2].includes(initial)?initial:0);
  walkthrough.querySelectorAll('[data-handoff-step]').forEach(button=>button.addEventListener('click',()=>handoff(Number(button.dataset.handoffStep))));
}
await renderLanguage();
