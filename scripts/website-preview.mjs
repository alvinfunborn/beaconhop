// Reproducible, local-only UI previews for website screenshots.
// Run: node scripts/website-preview.mjs
// Open http://127.0.0.1:1438/?preview=1&view=switcher&layer=tabs
// Or add &scene=editors. Settings: /?preview=1&sb=ready
// This Vite transform never changes the app's production source or build.
import {createServer} from 'vite';

const fixture = `
if (preview) {
  config.theme='dark'; config.language='en';
  const labels=['Project notes','API reference','Review changes','Research journal','Inbox','Settings'];
  const colors=['#315d83','#4f406d','#526a52','#69503b','#705267','#4b6566'];
  const images=colors.map((color,i)=>'data:image/svg+xml,'+encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="800">'+
    '<rect width="1200" height="800" fill="'+color+'"/>'+
    '<rect width="1200" height="42" fill="#20242e"/>'+
    '<circle cx="22" cy="21" r="6" fill="#e8827b"/><circle cx="42" cy="21" r="6" fill="#dbc171"/><circle cx="62" cy="21" r="6" fill="#87bb92"/>'+
    '<rect x="18" y="65" width="210" height="715" rx="5" fill="#171f2c"/>'+
    '<rect x="250" y="65" width="920" height="80" rx="6" fill="#ffffff22"/>'+
    '<text x="280" y="118" font-family="sans-serif" font-size="32" fill="#fff">'+labels[i]+'</text>'+
    '<path d="M280 200h600M280 245h750M280 290h660M280 335h720M280 380h560" stroke="#ffffff77" stroke-width="12"/>'+
    '<rect x="280" y="445" width="400" height="250" rx="8" fill="#ffffff22"/>'+
    '<rect x="710" y="445" width="400" height="250" rx="8" fill="#ffffff11"/></svg>'));
  if(session.layer==='tabs') {
    session.windows.forEach((w,i)=>{w.title=labels[i];w.hint='ASDFGH'[i];w.content.preview=true;});
    session.origin=structuredClone(session.windows[0]);
    if(new URLSearchParams(location.search).get('scene')==='editors') {
      const files=['App.tsx','engine.rs','README.md','package.json','analysis.ipynb'];
      session.windows=session.windows.slice(0,5).map((w,i)=>({...w,appName:'Visual Studio Code',title:files[i],
        content:{...w.content,provider:'vscode',presentation:'text',preview:false,
          subtitle:'Group '+(i%2+1)+' · /projects/beaconhop/'+(i<2?'src/':'')+files[i]}}));
      session.resultIds=session.windows.map(w=>w.id);
      session.origin=structuredClone(session.windows[0]);
    }
  }
  const originalWebsiteCall=call;
  call=async function(name,args={}) {
    if(name.includes('thumbnail'))return Object.fromEntries((args.ids??[]).map(id=>[id,images[Number(id)%6]]));
    return originalWebsiteCall(name,args);
  };
}
`;

const server=await createServer({
  server:{port:1438,host:'127.0.0.1',strictPort:true},
  plugins:[{name:'website-example-content',enforce:'pre',transform(code,id){
    if(id.replaceAll('\\','/').endsWith('/src/api.ts'))return code+'\n'+fixture;
  }}],
});
await server.listen();
server.printUrls();
