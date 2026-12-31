// Common feedback for the embedded WebViews, browser and offline library.
const feedback = (() => {
  const words = {
    loading: ["Carregando…", "Loading…", "Cargando…", "Chargement…", "Wird geladen…", "Caricamento…", "読み込み中…"],
    cancel: ["Cancelar","Cancel","Cancelar","Annuler","Abbrechen","Annulla","キャンセル"],
    remove: ["Excluir","Delete","Eliminar","Supprimer","Löschen","Elimina","削除"],
    undo: ["Esta ação não pode ser desfeita.", "This cannot be undone.", "Esta acción no se puede deshacer.", "Cette action est définitive.", "Dies kann nicht rückgängig gemacht werden.", "Questa operazione è irreversibile.", "この操作は元に戻せません。"],
    report: ["Excluir relatório local?", "Delete local report?", "¿Eliminar informe local?", "Supprimer le rapport local ?", "Lokalen Bericht löschen?", "Eliminare il report locale?", "ローカルレポートを削除しますか？"],
    avatar: ["Remover foto de perfil?", "Remove profile photo?", "¿Eliminar foto de perfil?", "Supprimer la photo de profil ?", "Profilbild löschen?", "Rimuovere la foto del profilo?", "プロフィール写真を削除しますか？"],
    comment: ["Excluir comentário?", "Delete comment?", "¿Eliminar comentario?", "Supprimer le commentaire ?", "Kommentar löschen?", "Eliminare il commento?", "コメントを削除しますか？"],
    file: ["Remover anexo?", "Remove attachment?", "¿Eliminar adjunto?", "Supprimer le fichier ?", "Anhang entfernen?", "Rimuovere l’allegato?", "添付ファイルを削除しますか？"],
    retry: ["Tentar novamente","Try again","Reintentar","Réessayer","Erneut versuchen","Riprova","再試行"],
    failure: ["Não foi possível carregar os dados.", "Could not load data.", "No se han podido cargar los datos.", "Chargement impossible.", "Laden fehlgeschlagen.", "Caricamento non riuscito.", "読み込みに失敗しました。"],
    empty: ["Nenhum relatório por aqui", "No reports yet", "Aún no hay informes", "Aucun rapport", "Noch keine Berichte", "Ancora nessun report", "レポートはまだありません"],
    none: ["Nenhum resultado", "No results", "Sin resultados", "Aucun résultat", "Keine Treffer", "Nessun risultato", "結果なし"],
    clear: ["Limpar busca", "Clear search", "Borrar búsqueda", "Effacer la recherche", "Suche löschen", "Cancella ricerca", "検索をクリア"],
    wait: ["Limite atingido. Tente novamente em", "Limit reached. Try again in", "Límite alcanzado. Inténtalo en", "Limite atteinte. Réessayez dans", "Limit erreicht. Neuer Versuch in", "Limite raggiunto. Riprova tra", "再試行まであと"],
    close: ["Fechar","Close","Cerrar","Fermer","Schließen","Chiudi","閉じる"]
  };
  function t(key) {
    const lang = document.documentElement.lang.split("-")[0];
    return words[key]?.[["pt","en","es","fr","de","it","ja"].indexOf(lang)] || window.bbT?.(key) || key;
  }
  function node(tag, cls, text) {
    const el = document.createElement(tag);
    el.className = cls;
    if (text) el.textContent = text;
    return el;
  }
  function button(label, action, cls = "btn btn-ghost btn-sm") {
    const el = node("button", cls, label);
    el.type = "button";
    el.addEventListener("click", action);
    return el;
  }
  function confirmRemoval(kind, name = "") {
    const title = t(kind);
    if (!window.HTMLDialogElement) return Promise.resolve(confirm([title, name, t("undo")].join("\n")));
    const dialog = node("dialog", "bb-dialog confirm-removal");
    const actions = node("div", "confirm-actions");
    const cancel = button(t("cancel"), () => dialog.close(), "btn btn-ghost");
    cancel.autofocus = true;
    actions.append(cancel, button(t("remove"), () => dialog.close("delete"), "btn btn-danger"));
    dialog.setAttribute("aria-label", title);
    dialog.append(node("h2", "", title));
    if (name) dialog.append(node("blockquote", "", name));
    dialog.append(node("p", "", t("undo")), actions);
    document.body.append(dialog);
    return new Promise(resolve => {
      dialog.addEventListener("close", () => {
        dialog.remove();
        resolve(dialog.returnValue === "delete");
      }, {once:true});
      dialog.showModal();
    });
  }
  function loading(box, count = 3) {
    box.replaceChildren();
    for (let i = 0; i < count; i++) {
      const skeleton = node("div", "bb-skeleton");
      if (!i) {
        skeleton.setAttribute("role","status");
        skeleton.setAttribute("aria-label",t("loading"));
      }
      skeleton.innerHTML = "<i></i><i></i><i></i>";
      box.append(skeleton);
    }
  }
  function state(box, msg, label, action) {
    const wrap = node("div", "bb-state");
    wrap.setAttribute("role","status");
    wrap.innerHTML = '<svg width="82" height="54" viewBox="0 0 82 54" fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.6" aria-hidden="true"><path opacity=".4" d="M3 45h76M18 50h46M9 19h5m-2.5-2.5v5M65 9h5m-2.5-2.5v5"/><circle cx="52" cy="16" r="9" fill="currentColor" opacity=".3"/><path d="M26 45v-7m-12 0h24l-7-10h4l-9-15-9 15h4zM57 45v-6m-9 0h18l-9-15zM42 45v-5m-3-7 6-11 4 7"/></svg>';
    wrap.append(node("strong","",msg));
    if (action) wrap.append(button(label, action));
    box.replaceChildren(wrap);
  }
  function error(box, retry) { state(box, t("failure"), t("retry"), retry); }
  function matches(item, query) {
    const normalize = s => s.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "");
    const s = item.session || item;
    const content = normalize([item.id, s.title, s.description || s.desc, s.expected_result, s.actual_result,
      s.visibility, JSON.stringify(s.steps), JSON.stringify(s.environment), JSON.stringify(s.logs),
      item.savedAt, item.videoBlob && item.videoName, item.file?.name].filter(Boolean).join(" "));
    return normalize(query.trim()).split(/\s+/).every(word => content.includes(word));
  }
  function cooldown(response, button) {
    if (!button || response.status !== 429) return;
    const retry = response.headers.get("Retry-After");
    const seconds = Number(retry) || (Date.parse(retry) - Date.now()) / 1000 || 60;
    const end = Date.now() + Math.max(1, seconds) * 1000;
    const status = node("p","bb-wait");
    status.setAttribute("role","timer");
    button.after(status);
    button.disabled = true;
    function tick() {
      const remaining = Math.ceil((end - Date.now()) / 1000);
      if (remaining <= 0) {
        status.remove();
        button.disabled = false;
        return;
      }
      status.textContent = t("wait") + " " + remaining + " s";
      setTimeout(tick, 1000);
    }
    tick();
  }
  // Block duplicate mutations while in flight and respect the server's retry window.
  async function send(button, url, options) {
    if (button.disabled) return null;
    button.disabled = true;
    button.setAttribute("aria-busy","true");
    let res;
    try {
      res = await fetch(url, options);
      cooldown(res, button);
      return res;
    } catch {
      toast("Falha de conexão. Verifique a rede e tente novamente.", true);
      return null;
    } finally {
      button.removeAttribute("aria-busy");
      if (res?.status !== 429) button.disabled = false;
    }
  }
  return { t, node, button, confirmRemoval, loading, state, error, matches, send };
})();
