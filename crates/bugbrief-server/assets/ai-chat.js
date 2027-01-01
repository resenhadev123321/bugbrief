// One-shot AI assistance in an existing report comment thread. No separate chat or history.
const bbAi = (() => {
  const langs=['pt','en','es','fr','de','it','ja'];
  const words={
    waiting:['Aguardando modelo gratuito…','Waiting for a free model…','Esperando un modelo gratuito…','En attente d’un modèle gratuit…','Warte auf ein kostenloses Modell…','Attendo un modello gratuito…','無料モデルの応答を待っています…'],
    published:['Resposta da IA publicada.','AI answer posted.','Respuesta de IA publicada.','Réponse IA publiée.','KI-Antwort veröffentlicht.','Risposta IA pubblicata.','AI の回答を投稿しました。'],
    login:['Entre na sua conta para chamar a IA.','Sign in to call AI.','Inicia sesión para llamar a la IA.','Connectez-vous pour utiliser l’IA.','Melde dich an, um die KI aufzurufen.','Accedi per usare l’IA.','AI を呼び出すにはログインしてください。'],
    quota:['Limite ou capacidade dos modelos gratuitos atingido. Tente mais tarde.','Free model limit or capacity reached. Try later.','Límite de modelos gratuitos alcanzado. Inténtalo más tarde.','Limite des modèles gratuits atteinte. Réessayez plus tard.','Limit kostenloser Modelle erreicht. Versuche es später.','Limite dei modelli gratuiti raggiunto. Riprova più tardi.','無料モデルの上限に達しました。後でお試しください。'],
    unconfigured:['A IA não está configurada ou a chave do servidor é inválida.','AI is not configured or the server key is invalid.','La IA no está configurada o la clave es inválida.','L’IA n’est pas configurée ou la clé est invalide.','KI nicht konfiguriert oder Serverschlüssel ungültig.','IA non configurata o chiave non valida.','AI が未設定か、サーバーキーが無効です。'],
    invalid_input:['A pergunta é muito longa ou inválida.','The question is too long or invalid.','La pregunta es demasiado larga o inválida.','La question est trop longue ou invalide.','Die Frage ist zu lang oder ungültig.','La domanda è troppo lunga o non valida.','質問が長すぎるか無効です。'],
    question_required:['Escreva uma pergunta. Apenas o dono pode compartilhar o resumo de um relatório privado.','Write a question. Only the owner can share a private report summary.','Escribe una pregunta. Solo el propietario puede compartir el resumen privado.','Écrivez une question. Seul le propriétaire peut partager le résumé privé.','Schreibe eine Frage. Nur der Eigentümer darf die private Zusammenfassung teilen.','Scrivi una domanda. Solo il proprietario può condividere il riepilogo privato.','質問を入力してください。非公開レポートの概要を共有できるのは所有者だけです。'],
    forbidden:['Você não tem mais acesso a este relatório.','You no longer have access to this report.','Ya no tienes acceso a este informe.','Vous n’avez plus accès à ce rapport.','Du hast keinen Zugriff mehr auf diesen Bericht.','Non hai più accesso a questo rapporto.','このレポートへのアクセス権がありません。'],
    error:['Não foi possível publicar uma resposta gratuita. Tente novamente.','Could not post a free answer. Try again.','No se pudo publicar una respuesta gratuita. Reintenta.','Impossible de publier une réponse gratuite. Réessayez.','Keine kostenlose Antwort verfügbar. Versuche es erneut.','Risposta gratuita non disponibile. Riprova.','無料の回答を投稿できませんでした。もう一度お試しください。'],
    question:['Pergunta enviada à IA','Question sent to AI','Pregunta enviada a la IA','Question envoyée à l’IA','Frage an die KI','Domanda inviata all’IA','AI への質問'],
    generated:['Resposta de IA · verifique antes de aplicar','AI-generated answer · verify before applying','Respuesta de IA · verifica antes de aplicar','Réponse IA · vérifiez avant d’appliquer','KI-Antwort · vor Anwendung prüfen','Risposta IA · verifica prima di applicare','AI の回答 · 適用前に確認してください'],
  };
  const language=()=>document.documentElement.lang.split('-')[0];
  const text=key=>words[key]?.[Math.max(0,langs.indexOf(language()))]||words[key]?.[0]||key;
  function buildRequest(question,lang){return {question:question.trim(),language:lang};}
  function errorKey(status,code){
    if(status===401)return 'login';
    if(status===403)return 'forbidden';
    if(status===429)return 'quota';
    if(code==='unconfigured')return 'unconfigured';
    if(code==='question_required')return 'question_required';
    if(status===400||status===413||status===422)return 'invalid_input';
    return 'error';
  }
  function bind({reportId,invite,onPublished}){
    const button=document.getElementById('call-report-ai'), input=document.getElementById('comment-body'), status=document.getElementById('report-ai-status');
    if(!button||!input||!status)return;
    let busy=false;
    button.addEventListener('click',async()=>{
      if(busy)return;
      const token=localStorage.getItem('bugbrief_token');
      if(!token){status.textContent=text('login');return;}
      const draft=input.value;
      if(draft.trim().length>4000){status.textContent=text('invalid_input');return;}
      busy=true;button.disabled=true;button.setAttribute('aria-busy','true');status.textContent=text('waiting');
      const controller=new AbortController();const timer=setTimeout(()=>controller.abort(),65000);
      try{
        const qs=invite?'?invite='+encodeURIComponent(invite):'';
        const response=await fetch('/api/reports/'+encodeURIComponent(reportId)+'/comments/ai'+qs,{
          method:'POST',headers:{'Content-Type':'application/json','Authorization':'Bearer '+token},cache:'no-store',signal:controller.signal,
          body:JSON.stringify(buildRequest(draft,language()))
        });
        const data=await response.json().catch(()=>({}));
        if(localStorage.getItem('bugbrief_token')!==token){status.textContent=text('login');return;}
        if(!response.ok){status.textContent=text(errorKey(response.status,data.code));return;}
        if(typeof data.comment_id!=='string')throw Error('Invalid response');
        if(input.value===draft)input.value='';
        status.textContent=text('published');
        if(onPublished)await onPublished();
      }catch{status.textContent=text('error');}
      finally{clearTimeout(timer);busy=false;button.disabled=false;button.removeAttribute('aria-busy');}
    });
  }
  return {bind,buildRequest,errorKey,text};
})();
if(typeof module!=='undefined')module.exports=bbAi;
