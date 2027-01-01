/* BugBrief native updater. Only stable releases and exact assets from the official repository. */
(function (root) {
  'use strict';
  const repo = 'resenhadev123321/bugbrief';
  const base = 'https://github.com/' + repo + '/releases/';
  const api = 'https://api.github.com/repos/' + repo + '/releases/latest';
  const suffix = {windows:'windows_x64.exe', linux:'amd64.AppImage', android:'android.apk'};
  const version = value => typeof value === 'string' && /^v?(0|[1-9]\d{0,8})\.(0|[1-9]\d{0,8})\.(0|[1-9]\d{0,8})$/.test(value) ? value.replace(/^v/,'').split('.').map(Number) : null;
  function compare(a,b) {
    const x=version(a), y=version(b);
    if (!x || !y) throw Error('Invalid version');
    for(let i=0;i<3;i++) if(x[i]!==y[i]) return x[i]>y[i]?1:-1;
    return 0;
  }
  function select(release, installed, platform) {
    if (!version(installed) || !version(release?.tag_name) || !Object.hasOwn(suffix,platform) ||
        release.draft !== false || release.prerelease !== false || !Array.isArray(release.assets)) throw Error('Invalid release');
    const tag=release.tag_name;
    if(compare(tag,installed)<=0) return {state:'current', version:installed};
    const name='BugBrief_'+tag.replace(/^v/,'')+'_'+suffix[platform];
    const url=base+'download/'+tag+'/'+name;
    const assets=release.assets.filter(a=>a?.name===name);
    if(assets.length!==1 || assets[0].state!=='uploaded' || !Number.isSafeInteger(assets[0].size) ||
       assets[0].size<=0 || assets[0].browser_download_url!==url)
      return {state:'missing',version:tag};
    return {state:'available',version:tag,url,notes:base+'tag/'+tag,size:assets[0].size};
  }
  const translations={
    pt:['Atualizações','Versão instalada','Verificar atualizações','Verificando…','Você está na versão mais recente.','Nova versão disponível','Baixar atualização','Notas da versão','Não foi possível verificar. Tente novamente.','Nova versão sem arquivo para este sistema.','O download abre no navegador. Instale após baixar.','Fechar'],
    en:['Updates','Installed version','Check for updates','Checking…','You are up to date.','New version available','Download update','Release notes','Unable to check. Try again.','New release has no file for this system.','The download opens in your browser. Install after downloading.','Close'],
    es:['Actualizaciones','Versión instalada','Buscar actualizaciones','Comprobando…','Tienes la última versión.','Nueva versión disponible','Descargar actualización','Notas de la versión','No se pudo comprobar. Inténtalo de nuevo.','La nueva versión no tiene archivo para este sistema.','La descarga se abre en el navegador. Instala después de descargar.','Cerrar'],
    fr:['Mises à jour','Version installée','Rechercher des mises à jour','Vérification…','Vous êtes à jour.','Nouvelle version disponible','Télécharger la mise à jour','Notes de version','Vérification impossible. Réessayez.','Aucun fichier disponible pour ce système.','Le téléchargement s’ouvre dans le navigateur. Installez ensuite.','Fermer'],
    de:['Updates','Installierte Version','Nach Updates suchen','Wird geprüft…','Sie sind auf dem neuesten Stand.','Neue Version verfügbar','Update herunterladen','Versionshinweise','Prüfung fehlgeschlagen. Erneut versuchen.','Kein Update für dieses System verfügbar.','Der Download öffnet sich im Browser. Danach installieren.','Schließen'],
    it:['Aggiornamenti','Versione installata','Controlla aggiornamenti','Verifica in corso…','Hai la versione più recente.','Nuova versione disponibile','Scarica aggiornamento','Note di rilascio','Verifica non riuscita. Riprova.','Nessun file per questo sistema.','Il download si apre nel browser. Installa dopo averlo scaricato.','Chiudi'],
    ja:['アップデート','インストール済みバージョン','更新を確認','確認中…','最新バージョンです。','新しいバージョンがあります','アップデートをダウンロード','リリースノート','確認できませんでした。再試行してください。','このシステム用のファイルがありません。','ブラウザーでダウンロードを開始します。完了後にインストールしてください。','閉じる']
  };
  function mount(config) {
    if (!version(config?.version) || !Object.hasOwn(suffix,config.platform) || root.top!==root.self) return;
    const init=()=>{
      if(document.getElementById('bb-updates-trigger'))return;
      const t=()=>translations[(document.documentElement.lang||'en').toLowerCase().split('-')[0]]||translations.en;
      const mk=(tag,cls)=>{const el=document.createElement(tag);if(cls)el.className=cls;return el;};
      const style=mk('style');style.textContent='#bb-update-panel{position:fixed;bottom:20px;right:20px;z-index:1000;width:min(360px,calc(100vw - 40px));padding:18px;background:var(--surface,#141a17);border:1px solid var(--border,#465247);border-radius:14px;color:var(--text,#eee);box-shadow:0 8px 32px #0008;font:inherit}#bb-update-panel[hidden]{display:none}#bb-update-panel button,#bb-update-panel a{margin:6px 5px 0 0}#bb-update-panel p{margin:10px 0;overflow-wrap:anywhere;font-size:13px}#bb-updates-trigger.bb-floating-update{position:fixed;bottom:12px;right:12px;z-index:999;background:var(--surface,#141a17);color:var(--text,#eee);border:1px solid var(--border,#465247);padding:9px 12px;border-radius:9px}#bb-updates-trigger[data-available=true]{color:var(--green,#9cf079)}';
      document.head.append(style);
      const nav=document.querySelector('#navigation');
      const trigger=mk('button',nav?'nav-btn':'btn bb-floating-update');trigger.type='button';trigger.id='bb-updates-trigger';trigger.setAttribute('aria-expanded','false');
      const panel=mk('section');panel.id='bb-update-panel';panel.hidden=true;panel.setAttribute('role','region');panel.setAttribute('aria-labelledby','bb-update-title');
      const heading=mk('strong');heading.id='bb-update-title';const current=mk('p');const status=mk('p');status.setAttribute('role','status');status.setAttribute('aria-live','polite');
      const check=mk('button','btn btn-ghost btn-sm');check.type='button';
      const download=mk('a','btn btn-primary btn-sm');const notes=mk('a','btn btn-ghost btn-sm');const hint=mk('p');
      const close=mk('button','btn btn-ghost btn-sm');close.type='button';
      panel.append(heading,current,status,check,download,notes,hint,close);document.body.append(panel);
      (nav||document.body).append(trigger);
      let result={state:'idle'},busy=false,last=0;
      function render(){
        const l=t();
        trigger.textContent=l[0]+(result.state==='available'?' •':'');
        trigger.dataset.available=String(result.state==='available');
        heading.textContent=l[0];current.textContent=l[1]+': '+config.version;
        status.textContent=busy?l[3]:result.state==='current'?l[4]:result.state==='available'?l[5]+': '+result.version:result.state==='missing'?l[9]:result.state==='error'?l[8]:'';
        check.textContent=l[2];check.disabled=busy;
        download.textContent=l[6];notes.textContent=l[7];hint.textContent=l[10];close.textContent=l[11];
        const available=result.state==='available'&&!busy;
        [download,notes,hint].forEach(el=>{el.hidden=!available;el.style.display=available?'':'none';});
        if(available){download.href=result.url;notes.href=result.notes;}else{download.removeAttribute('href');notes.removeAttribute('href');}
      }
      function show(open){panel.hidden=!open;trigger.setAttribute('aria-expanded',String(open));}
      async function getRelease(signal) {
        if(config.platform==='android' && root.BugBriefAndroid &&
            typeof root.BugBriefAndroid.requestUpdateRelease==='function'){
          return new Promise((resolve,reject)=>{
            const cleanup=()=>{root.removeEventListener('bugbrief-update-release',received);signal.removeEventListener('abort',aborted);};
            const received=e=>{cleanup();try{resolve(JSON.parse(e.detail));}catch(err){reject(err);}};
            const aborted=()=>{cleanup();reject(Error('Timeout'));};
            root.addEventListener('bugbrief-update-release',received,{once:true});
            signal.addEventListener('abort',aborted,{once:true});
            try{root.BugBriefAndroid.requestUpdateRelease();}catch(err){cleanup();reject(err);}
          });
        }
        const response=await fetch(api,{headers:{Accept:'application/vnd.github+json'},credentials:'omit',cache:'no-store',redirect:'error',referrerPolicy:'no-referrer',signal});
        if(!response.ok)throw Error('HTTP '+response.status);
        return response.json();
      }
      async function refresh(manual=false){
        if(busy||(!manual&&Date.now()-last<30*60*1000))return;
        busy=true;render();const control=new AbortController();const timer=setTimeout(()=>control.abort(),10000);
        try{
          const next=select(await getRelease(control.signal),config.version,config.platform);
          if(next.state==='available' && (result.version!==next.version||result.state!=='available'))show(true);
          result=next;
        }catch{result={state:'error'};}finally{busy=false;last=Date.now();clearTimeout(timer);render();}
      }
      trigger.addEventListener('click',()=>{show(panel.hidden);if(result.state==='idle')refresh();});
      check.addEventListener('click',()=>refresh(true));
      close.addEventListener('click',()=>{show(false);trigger.focus();});
      document.addEventListener('keydown',e=>{if(e.key==='Escape'&&!panel.hidden){show(false);trigger.focus();}});
      new MutationObserver(render).observe(document.documentElement,{attributes:true,attributeFilter:['lang']});
      document.addEventListener('visibilitychange',()=>{if(!document.hidden)refresh();});
      root.addEventListener('online',()=>refresh(true));
      setInterval(()=>{if(!document.hidden)refresh();},30*60*1000);
      render();refresh();
    };
    if(document.readyState==='loading')document.addEventListener('DOMContentLoaded',init,{once:true});else init();
  }
  const updater={compare,select,mount};
  if(typeof module==='object'&&module.exports)module.exports=updater;
  else root.BugBriefUpdater=updater;
})(typeof window==='object'?window:globalThis);
