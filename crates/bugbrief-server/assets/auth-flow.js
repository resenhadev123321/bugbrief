// Shared by browser, desktop and Android online WebViews; challenges stay in memory.
const bbAuth = (() => {
  const words = {
    title:["Confirme seu e-mail","Confirm your email","Confirma tu correo","Confirmez votre e-mail","E-Mail bestätigen","Conferma la tua email","メールアドレスの確認"],
    email:["Digite o código enviado para seu e-mail.","Enter the code sent to your email.","Introduce el código enviado a tu correo.","Saisissez le code envoyé par e-mail.","Geben Sie den E-Mail-Code ein.","Inserisci il codice ricevuto via email.","メールで届いたコードを入力してください。"],
    emailDelay:["O e-mail pode demorar até 5 minutos para chegar após o envio. Confira também a caixa de spam.","Email may take up to 5 minutes to arrive after sending. Check your spam folder too.","El correo puede tardar hasta 5 minutos en llegar después del envío. Revisa también la carpeta de spam.","L’e-mail peut mettre jusqu’à 5 minutes à arriver après son envoi. Vérifiez aussi les courriers indésirables.","Die E-Mail kann nach dem Versand bis zu 5 Minuten dauern. Prüfen Sie auch den Spam-Ordner.","L’e-mail può richiedere fino a 5 minuti per arrivare dopo l’invio. Controlla anche la cartella spam.","メールの送信後、到着まで最大5分かかる場合があります。迷惑メールフォルダも確認してください。"],
    code:["Código de 6 dígitos","6-digit code","Código de 6 dígitos","Code à 6 chiffres","6-stelliger Code","Codice a 6 cifre","6 桁のコード"],
    confirm:["Confirmar","Confirm","Confirmar","Confirmer","Bestätigen","Conferma","確認"],
    resend:["Reenviar código","Resend code","Reenviar código","Renvoyer le code","Code erneut senden","Invia di nuovo","コードを再送"],
    sent:["Código reenviado.","Code sent again.","Código reenviado.","Code renvoyé.","Code erneut gesendet.","Codice reinviato.","コードを再送しました。"],
    failed:["Não foi possível enviar o e-mail. Aguarde e tente reenviar.","Email delivery failed. Wait and retry.","No se pudo enviar el correo. Espera y reintenta.","Échec de l’envoi. Réessayez plus tard.","E-Mail konnte nicht gesendet werden. Bitte erneut versuchen.","Invio non riuscito. Attendi e riprova.","メール送信に失敗しました。しばらくして再試行してください。"],
  };
  function t(k) {return words[k]?.[["pt","en","es","fr","de","it","ja"].indexOf(document.documentElement.lang.split("-")[0])] || words[k]?.[0] || feedback.t(k);}
  const el=(tag,cls,txt)=>{const n=document.createElement(tag);n.className=cls||"";if(txt)n.textContent=txt;return n;};
  function input(label,type="text") {
    const wrap=el("label","field"); wrap.append(el("span","label",label)); const i=el("input");i.type=type;i.required=true;wrap.append(i);return [wrap,i];
  }
  function otpInput(){const [wrap,i]=input(t("code"));i.inputMode="numeric";i.autocomplete="one-time-code";i.pattern="[0-9]{6}";i.maxLength=6;return [wrap,i];}
  function button(label,cls="btn btn-ghost"){const b=el("button",cls,label);b.type="button";return b;}
  function open(title) {
    const d=el("dialog","bb-dialog"); d.style.width="min(420px,calc(100vw - 32px))";d.style.maxHeight="calc(100dvh - 32px)";d.style.overflow="auto";
    d.setAttribute("aria-label",title);d.append(el("h2","",title));const content=el("div","");d.append(content);document.body.append(d);
    let resolve;const result=new Promise(r=>resolve=r);let done=false;
    const finish=value=>{if(done)return;done=true;d.remove();resolve(value);};
    d.addEventListener("cancel",e=>{e.preventDefault();finish(null);});d.addEventListener("close",()=>finish(null));
    const cancel=button(feedback.t("cancel"));cancel.onclick=()=>finish(null);d.append(cancel);
    if(typeof d.showModal==="function")d.showModal();else {d.setAttribute("open","");d.style.position="fixed";d.style.zIndex="99999";d.style.inset="0";d.style.margin="auto";}
    return {content,finish,result,alive:()=>!done};
  }
  function deliveryNotice(method) {return method==="email"?t("emailDelay"):null;}
  function session(data){return data && typeof data.token==="string" && data.token.length>20 && typeof data.email==="string" && typeof data.user_id==="string";}
  async function post(path,body,token) {
    const headers={"Content-Type":"application/json"};if(token)headers.Authorization="Bearer "+token;
    const r=await fetch(path,{method:"POST",headers,body:JSON.stringify(body),cache:"no-store"});
    return {r,d:await r.json().catch(()=>({}))};
  }
  async function complete(response,data) {
    if(response.ok && session(data))return data;
    if(!response.ok || data.verification_required!==true || typeof data.challenge!=="string" || !/^[a-f0-9]{64}$/.test(data.challenge) || data.method!=="email")throw Error(data.error || feedback.t("failure"));
    const challenge=data.challenge; const modal=open(t("title"));const form=el("form","");const status=el("p","");status.setAttribute("role","status");
    const [wrap,code]=otpInput();const confirm=button(t("confirm"),"btn btn-primary");confirm.type="submit";const resend=button(t("resend"));
    let busy=false,until=Date.now()+60000,timer;
    const tick=()=>{if(!modal.alive()){clearInterval(timer);return;}let seconds=Math.ceil(Math.max(0,until-Date.now())/1000);resend.disabled=busy||seconds>0;resend.textContent=t("resend")+(seconds?" ("+seconds+"s)":"");};
    form.append(el("p","",t("email")));
    const notice=deliveryNotice(data.method);
    if(notice){
      const hint=el("p","",notice);
      hint.setAttribute("role","note");
      hint.style.cssText="padding:12px;margin:8px 0 16px;border:1px solid var(--border);border-radius:8px;line-height:1.5";
      form.append(hint);
    }
    form.append(wrap,status,confirm,resend); modal.content.append(form); if(data.delivery_failed)status.textContent=t("failed");
    timer=setInterval(tick,1000);tick();code.focus();
    form.onsubmit=async e=>{e.preventDefault();if(busy)return;busy=true;confirm.disabled=true;tick();try{
      const {r,d}=await post("/api/auth/verify-email",{challenge,code:code.value});
      if(!modal.alive())return;
      if(r.ok && session(d)){modal.finish(d);return;}
      status.textContent=d.error||feedback.t("failure");code.value="";code.focus();
    }catch{status.textContent=feedback.t("failure");}finally{busy=false;confirm.disabled=false;tick();}};
    resend.onclick=async()=>{if(busy || Date.now()<until)return;busy=true;confirm.disabled=true;tick();try{
      const {r,d}=await post("/api/auth/otp/resend",{challenge});status.textContent=r.ok?t("sent"):(d.error||t("failed"));until=Date.now()+1000*(Number(r.headers.get("Retry-After"))||60);
    }catch{status.textContent=t("failed");until=Date.now()+60000;}finally{busy=false;confirm.disabled=false;tick();}};
    return modal.result;
  }
  return {complete,t,session,deliveryNotice};
})();
if(typeof module!=="undefined")module.exports=bbAuth;
