// Open a stored report without replacing the current draft.
function openLocalDetails(item) {
  const { node, button, t } = feedback;
  const dialog = node("dialog", "bb-dialog local-detail");
  const s = item.session;
  dialog.setAttribute("aria-label", s.title);
  dialog.append(button(t("close"), () => dialog.close()), node("h2","",s.title));
  for (const [label,value] of [
    ["lbl_desc", s.description], ["lbl_expected",s.expected_result], ["lbl_actual", s.actual_result],
    ["v_steps_title", s.steps?.map(step => step.summary).join("\n")],
    ["v_env_title", Object.values(s.environment || {}).filter(Boolean).join(" · ")],
    ["v_logs_title", s.logs?.map(log => log.message).join("\n")]
  ]) {
    if (value) dialog.append(node("strong","",t(label)), node("p","",value));
  }
  let url;
  if (item.videoBlob && /^(video|image)\//.test(item.videoBlob.type)) {
    const media = node(item.videoBlob.type.startsWith("video/") ? "video" : "img", "");
    media.controls = true;
    media.alt = item.videoName;
    url = media.src = URL.createObjectURL(item.videoBlob);
    dialog.append(node("p","",item.videoName), media);
  }
  dialog.onclose = () => {
    if (url) URL.revokeObjectURL(url);
    dialog.remove();
  };
  document.body.append(dialog);
  dialog.showModal();
}

(() => {
  const { node, button, t, matches } = feedback;
  const trigger = document.getElementById("global-search");
  const dialog = node("dialog","bb-dialog search-panel");
  const bar = node("div","search-tools");
  const field = node("input","");
  field.type = "search";
  field.maxLength = 180;
  field.autocomplete = "off";
  const exit = button("Esc", () => dialog.close());
  bar.append(field,exit);
  const scope = node("label","scope");
  const localOnly = node("input","");
  localOnly.type = "checkbox";
  const scopeText = node("span","");
  scope.append(localOnly,scopeText);
  const results = node("div","search-results");
  results.setAttribute("aria-live","polite");
  dialog.append(bar, scope, results);
  document.body.append(dialog);

  let timer, request, local;
  function stop() {
    clearTimeout(timer);
    request?.abort();
  }
  dialog.onclose = () => {
    stop();
    results.replaceChildren();
    local = null;
  };
  function open() {
    if (document.querySelector("dialog[open]")) return;
    setMenu(false);
    local = listLocalReports().then(rows => rows.sort((a,b) => b.savedAt.localeCompare(a.savedAt))).catch(() => null);
    field.placeholder = t("global_hint");
    field.setAttribute("aria-label",t("btn_search"));
    scopeText.textContent = t("vis_local_t");
    exit.setAttribute("aria-label",t("close"));
    dialog.setAttribute("aria-label",t("btn_search"));
    field.value = "";
    dialog.showModal();
    field.focus();
    search();
  }
  trigger.addEventListener("click",open);
  document.addEventListener("keydown", event => {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
      event.preventDefault();
      if (dialog.open) dialog.close();
      else open();
    }
  });
  dialog.addEventListener("keydown", event => {
    if (event.key === "Escape") { event.preventDefault(); dialog.close(); return; }
    if (event.key === "Enter" && event.target === field && !event.isComposing) {
      event.preventDefault();
      results.querySelector(".search-row")?.click();
    }
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    event.preventDefault();
    const choices = [field,...results.querySelectorAll(".search-row")];
    const next = choices.indexOf(document.activeElement) + (event.key === "ArrowDown" ? 1 : -1);
    choices[(next + choices.length) % choices.length].focus();
  });
  function row(title, section, icon, action) {
    const btn = button("", () => { dialog.close(); action(); }, "search-row");
    btn.innerHTML = '<svg class="ico"><use href="#ci-' + icon + '"/></svg>';
    btn.append(node("span","",title), node("small","",section));
    results.append(btn);
  }
  async function search() {
    stop();
    const controller = request = new AbortController();
    const query = field.value.trim();
    const stored = await local;
    if (controller.signal.aborted) return;
    results.replaceChildren();
    for (const link of document.querySelectorAll(".nav-btn")) {
      const view = link.dataset.view;
      const title = link.querySelector("[data-i18n]").textContent;
      const labels = view ? [...document.querySelectorAll("#view-" + view + " [data-i18n]")]
        .map(el => el.textContent).join(" ") : "";
      if (matches({title,desc:labels},query)) {
        const icon = ({new:"add-plus",local:"folder",cloud:"cloud",profile:"user-01",account:"settings"})[view] || "globe";
        row(title,t("workspace"),icon,() => link.click());
      }
    }
    if (!stored) results.append(node("p","scope",t("failure")));
    for (const item of stored || []) {
      if (matches(item,query)) row(item.session.title,t("nav_local"),"file-document",() => openLocalDetails(item));
    }
    const empty = () => {
      if (!results.childElementCount) feedback.state(results,t("none"),t("clear"),() => {
        field.value = "";
        field.focus();
        search();
      });
    };
    if (!query || localOnly.checked) { empty(); return; }
    const token = localStorage.getItem("bugbrief_token");
    const pending = node("div","");
    feedback.loading(pending,1);
    results.append(pending);
    timer = setTimeout(async () => {
      const endpoints = [["/api/public/reports","nav_community","globe"]];
      if (token) endpoints.unshift(["/api/reports","nav_cloud","cloud"]);
      const ids = new Set();
      let failed = false;
      await Promise.all(endpoints.map(async ([path, label, icon]) => {
        try {
          const headers = label === "nav_cloud" ? {Authorization:"Bearer " + token} : {};
          const res = await fetch(path+"?q="+encodeURIComponent(query),{headers,signal:controller.signal});
          if (!res.ok) throw Error();
          const data = await res.json();
          if (controller.signal.aborted || token !== localStorage.getItem("bugbrief_token")) return;
          for (const item of data.reports || []) {
            if (ids.has(item.id)) continue;
            ids.add(item.id);
            row(item.title,t(label),icon,() => location.assign("/r/" + encodeURIComponent(item.id)));
          }
        } catch { failed = true; }
      }));
      if (controller.signal.aborted) return;
      pending.remove();
      if (failed) results.append(button(t("failure")+" "+t("retry"), search));
      empty();
    },300);
  }
  field.addEventListener("input",search);
  localOnly.addEventListener("change",search);
})();
