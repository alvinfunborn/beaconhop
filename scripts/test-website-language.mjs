import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {resolveLanguage,readPreference,matchLanguage} from '../docs/language.js';
const languages=JSON.parse(await readFile(new URL('../docs/languages.json',import.meta.url),'utf8'));
test('browser language priorities, regional variants and fallback',()=>{
  assert.equal(resolveLanguage('auto',['xx-YY','ja-JP','en-US'],languages),'ja');
  assert.equal(resolveLanguage('auto',['pt-BR'],languages),'pt');
  assert.equal(resolveLanguage('auto',['ar-EG'],languages),'ar');
  assert.equal(resolveLanguage('auto',['xx-YY'],languages),'en');
});
test('Chinese script preference takes precedence over region',()=>{
  assert.equal(matchLanguage('zh-HK',languages),'zh-TW');
  assert.equal(matchLanguage('zh-Hant-CN',languages),'zh-TW');
  assert.equal(matchLanguage('zh-Hans-TW',languages),'zh');
});
test('explicit selection overrides browser; invalid or blocked storage follows browser',()=>{
  assert.equal(resolveLanguage('fr',['ja-JP'],languages),'fr');
  assert.equal(readPreference(()=> 'invalid',languages),'auto');
  assert.equal(readPreference(()=>{throw Error('Storage blocked');},languages),'auto');
  assert.equal(readPreference(()=> 'auto',languages),'auto');
});
test('every registered locale covers every page, attribute and demo message',async()=>{
  const english=JSON.parse(await readFile(new URL('../docs/locales/en.json',import.meta.url),'utf8'));
  const keys=Object.keys(english).sort();
  for(const language of languages){
    const catalog=JSON.parse(await readFile(new URL(`../docs/locales/${language.code}.json`,import.meta.url),'utf8'));
    assert.deepEqual(Object.keys(catalog).sort(),keys,language.code);
    for(const [key,value] of Object.entries(catalog)){
      assert.equal(typeof value,'string');assert.ok(value.trim(),`${language.code}: ${key}`);
      assert.ok(!/ZXQ\d+ZXQ/.test(value),`${language.code}: unrestored product name at ${key}`);
    }
  }
});
test('all translated HTML text and attributes refer to catalog entries',async()=>{
  const catalog=JSON.parse(await readFile(new URL('../docs/locales/en.json',import.meta.url),'utf8'));
  for(const page of ['index','setup','privacy']){
    const html=await readFile(new URL(`../docs/${page}.html`,import.meta.url),'utf8');
    for(const match of html.matchAll(/data-i18n(?:-(?:alt|aria-label|content))?="([^"]+)"/g)){
      assert.ok(Object.hasOwn(catalog,match[1]),`${page}: ${match[1]}`);
    }
  }
});
