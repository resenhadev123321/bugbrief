//! Built-in client-side i18n engine supporting Auto (system/country) + 7 languages:
//! PT (Português), EN (English), ES (Español), FR (Français), DE (Deutsch), IT (Italiano), JA (日本語).
//! Zero external dependencies — works offline in Linux AppImage, Windows .exe, Android APK, and Web.

pub const I18N_CSS: &str = r#"
.lang-wrap { position: relative; display: inline-block; }
.lang-trigger {
  display: inline-flex; align-items: center; gap: 6px;
  padding: 6px 10px; border-radius: 9px;
  border: 1px solid var(--border); background: var(--surface);
  color: var(--text); font: inherit; font-size: 12px; font-weight: 700;
  cursor: pointer; transition: border-color .14s ease, color .14s ease;
}
.lang-trigger:hover { border-color: var(--green); color: var(--green); }
.lang-menu {
  position: absolute; right: 0; top: calc(100% + 6px); min-width: 215px;
  background: #0b100b; border: 1px solid var(--border-strong);
  border-radius: 12px; padding: 6px; z-index: 200;
  box-shadow: 0 18px 40px -12px rgba(0,0,0,0.92);
}
.lang-menu.up { top: auto; bottom: calc(100% + 6px); left: 0; right: auto; }
.lang-auto {
  display: flex; justify-content: space-between; align-items: center;
  width: 100%; padding: 8px 10px; border: 0; background: transparent;
  color: var(--muted); font: inherit; font-size: 12px; cursor: pointer;
  border-radius: 8px; text-align: left;
}
.lang-auto:hover { background: var(--surface-hover); color: var(--text); }
.lang-auto.active { color: var(--green); font-weight: 700; }
.lang-sep { height: 1px; background: var(--border); margin: 5px 4px; }
.lang-opt {
  display: flex; justify-content: space-between; align-items: center;
  width: 100%; padding: 8px 10px; border: 0; background: transparent;
  color: var(--text-soft); font: inherit; font-size: 13px; cursor: pointer;
  border-radius: 8px; text-align: left;
}
.lang-opt:hover { background: var(--surface-hover); color: var(--text); }
.lang-opt.active {
  background: var(--green-dim); color: var(--green); font-weight: 700;
}
.lang-code { font-size: 11px; color: var(--muted); font-family: ui-monospace, monospace; margin-left: 8px; }
.lang-opt.active .lang-code { color: var(--green); }
"#;

pub const I18N_SCRIPT: &str = r##"
<script>
(function () {
  const LANGS = [
    { code: "pt", label: "Português", tag: "PT" },
    { code: "en", label: "English", tag: "EN" },
    { code: "es", label: "Español", tag: "ES" },
    { code: "fr", label: "Français", tag: "FR" },
    { code: "de", label: "Deutsch", tag: "DE" },
    { code: "it", label: "Italiano", tag: "IT" },
    { code: "ja", label: "日本語", tag: "JA" },
  ];

  const DICT = {
    pt: {
      auto_label: "Automático (país)",
      nav_new: "Novo relatório",
      nav_local: "Salvos no app",
      nav_cloud: "Na nuvem",
      nav_community: "Comunidade",
      nav_account: "Conta e servidor",
      nav_profile: "Meu perfil",
      prof_h1: "Personalizar",
      prof_h2: "perfil",
      prof_sub: "Personalize sua foto, nome, bio e site exibidos na comunidade BugBrief.",
      prof_photo: "Foto de perfil",
      prof_photo_hint: "PNG, JPG, WebP ou GIF de até 2 MB",
      prof_upload: "Escolher foto",
      prof_remove: "Remover foto",
      prof_display_name: "Nome de exibição",
      prof_bio: "Bio",
      prof_bio_ph: "Conte um pouco sobre você, sua stack ou projeto...",
      prof_website: "Site / Portfólio",
      prof_website_ph: "https://seusite.com",
      prof_save: "Salvar perfil",
      prof_login_needed: "Entre ou crie uma conta para personalizar sua foto, nome, bio e site.",
      prof_go_login: "Ir para Login / Cadastro",
      auth_tab_login: "Entrar",
      auth_tab_register: "Criar conta",
      lbl_pass_confirm: "Confirmar senha",
      sec_title: "Segurança da conta",
      lbl_curr_pass: "Senha atual",
      lbl_new_pass: "Nova senha (mín. 8 caracteres)",
      btn_change_pass: "Atualizar senha",
      btn_logout_all: "Encerrar todas as sessões",
      new_title_1: "Novo",
      new_title_2: "relatório",
      new_sub: "Descreva o problema e anexe evidências para ajudar a reproduzir o bug.",
      redaction_active: "Filtro de dados",
      lbl_title: "Título do bug",
      ph_title: "Ex.: Erro ao salvar o pedido",
      lbl_desc: "Descrição",
      ph_desc: "O que aconteceu e em qual contexto?",
      lbl_expected: "Resultado esperado",
      ph_expected: "Ex.: Pedido salvo com sucesso",
      lbl_actual: "Resultado obtido",
      ph_actual: "Ex.: Erro 500 ao salvar",
      lbl_steps: "Passos para reproduzir (1 por linha)",
      ph_steps: "1. Abrir página de pagamento\n2. Preencher formulário\n3. Clicar em Confirmar",
      lbl_media: "Evidências",
      drop_title: "Arraste ou clique para anexar",
      drop_sub: "MP4, WebM, MOV ou imagem",
      btn_record: "Gravar tela",
      btn_stop_rec: "Parar gravação",
      btn_pick_file: "Escolher arquivo",
      lbl_visibility: "Visibilidade",
      vis_local_t: "Somente local",
      vis_local_d: "Apenas neste dispositivo",
      vis_priv_t: "Privado",
      vis_priv_d: "Só por e-mail autorizado ou convite",
      vis_pub_t: "Público",
      vis_pub_d: "Visível para toda a comunidade",
      lbl_allowed: "E-mails autorizados (separados por vírgula)",
      btn_save_local: "Salvar localmente",
      btn_send_site: "Enviar relatório",
      local_h1: "Salvos no",
      local_h2: "app",
      local_sub: "Seus relatórios e vídeos armazenados offline neste dispositivo.",
      stat_total: "Total no app",
      stat_videos: "Com anexo",
      stat_synced: "Sincronizados",
      cloud_h1: "Na",
      cloud_h2: "nuvem",
      cloud_sub: "Relatórios enviados por você ou compartilhados com a sua conta.",
      acc_h1: "Conta e",
      acc_h2: "servidor",
      acc_sub: "Entre para compartilhar relatórios e participar da comunidade.",
      lbl_name: "Nome",
      ph_name: "Seu nome",
      lbl_email: "E-mail",
      lbl_pass: "Senha (mín. 8 caracteres)",
      btn_login: "Entrar",
      btn_register: "Criar conta",
      btn_logout: "Sair da conta",
      btn_change_srv: "Alterar endereço do servidor",
      exp_h1: "Base pública de",
      exp_h2: "bugs",
      exp_sub: "Encontre relatos, assista aos vídeos e ajude a resolver bugs.",
      global_hint: "Buscar páginas, relatórios e comentários",
      ph_search: "Buscar em relatórios públicos e comentários",
      btn_search: "Buscar",
      btn_report_bug: "Reportar bug",
      flt_all: "Todos",
      flt_video: "Com vídeo",
      flt_solved: "Resolvidos",
      v_explore: "Explorar bugs",
      v_back: "Voltar ao App",
      v_copy_md: "Copiar Markdown",
      v_solved: "Resolvido",
      v_media_title: "Evidências em vídeo / imagem",
      v_media_hint: "Clique no tempo de um comentário abaixo para pular no vídeo",
      v_steps_title: "Passos para reproduzir",
      v_env_title: "Ambiente",
      v_logs_title: "Logs (com redaction)",
      v_comments_title: "Comunidade & ajuda",
      v_comment_auth_hint: "Entre ou crie uma conta rápida para comentar e ajudar a resolver este bug:",
      v_comment_lbl: "Escreva uma dica, pergunta ou possível solução",
      v_comment_ph: "Ex.: No segundo 0:12 dá pra ver que o header Content-Type faltou...",
      v_pin_video: "Marcar momento atual do vídeo",
      v_publish_comment: "Publicar comentário",
      v_gate_title: "Acesso restrito",
      v_gate_desc: "Este relatório é privado. Entre com uma conta autorizada pelo criador para assistir ao vídeo e comentar.",
      v_gate_btn: "Entrar e visualizar",
      off_sub: "Modo local no celular (offline)",
      off_srv_btn: "Servidor",
      off_new: "Novo relatório local (com vídeo)",
      off_pick: "Escolher vídeo / imagem",
      off_save: "Salvar no celular (local)",
      off_saved_list: "Relatórios salvos neste celular",
      off_retry: "Tentar conectar",
      off_change_url: "Trocar URL do servidor",
      workspace: "Área de trabalho",
      settings: "Configurações",
      details: "Detalhes do bug",
      per_line: "Um por linha",
      remove: "Remover",
    },
    en: {
      auto_label: "Automatic (country)",
      nav_new: "New Report",
      nav_local: "Saved in App",
      nav_cloud: "My Online Reports",
      nav_community: "Community",
      nav_account: "Account & Server",
      nav_profile: "My Profile",
      prof_h1: "Customize",
      prof_h2: "profile",
      prof_sub: "Customize your photo, display name, bio, and website shown in the BugBrief community.",
      prof_photo: "Profile photo",
      prof_photo_hint: "PNG, JPG, WebP, or GIF up to 2 MB",
      prof_upload: "Choose photo",
      prof_remove: "Remove photo",
      prof_display_name: "Display name",
      prof_bio: "Bio",
      prof_bio_ph: "Tell the community a bit about yourself, your stack, or project...",
      prof_website: "Website / Portfolio",
      prof_website_ph: "https://yoursite.com",
      prof_save: "Save profile",
      prof_login_needed: "Sign in or create an account to customize your photo, name, bio, and website.",
      prof_go_login: "Go to Sign in / Register",
      auth_tab_login: "Sign in",
      auth_tab_register: "Create account",
      lbl_pass_confirm: "Confirm password",
      sec_title: "Account security",
      lbl_curr_pass: "Current password",
      lbl_new_pass: "New password (min. 8 characters)",
      btn_change_pass: "Update password",
      btn_logout_all: "Sign out all sessions",
      new_title_1: "New",
      new_title_2: "report",
      new_sub: "Describe the issue and attach evidence to help others reproduce it.",
      redaction_active: "Redaction active",
      lbl_title: "Bug title",
      ph_title: "e.g. Save button hangs with HTTP 500 at checkout",
      lbl_desc: "Problem description",
      ph_desc: "Briefly explain the context and what happens in the video...",
      lbl_expected: "Expected result",
      ph_expected: "Should save and confirm",
      lbl_actual: "Actual result",
      ph_actual: "Infinite spinner and 500 error",
      lbl_steps: "Steps to reproduce (1 per line)",
      ph_steps: "1. Open checkout page\n2. Fill out the form\n3. Click Confirm",
      lbl_media: "Evidence",
      drop_title: "Drop or click to attach",
      drop_sub: "MP4, WebM, MOV or image",
      btn_record: "Record screen",
      btn_stop_rec: "Stop recording",
      btn_pick_file: "Choose file",
      lbl_visibility: "Visibility",
      vis_local_t: "Local only",
      vis_local_d: "Only on this device",
      vis_priv_t: "Private",
      vis_priv_d: "Approved emails or invite only",
      vis_pub_t: "Public",
      vis_pub_d: "Visible to everyone in the community",
      lbl_allowed: "Authorized emails (comma-separated)",
      btn_save_local: "Save locally",
      btn_send_site: "Upload to site",
      local_h1: "Saved in",
      local_h2: "app",
      local_sub: "Your reports and videos stored offline on this device.",
      stat_total: "Total in app",
      stat_videos: "With video",
      stat_synced: "Synced online",
      cloud_h1: "My online",
      cloud_h2: "reports",
      cloud_sub: "Reports uploaded or shared with you on Neon — open to read community comments.",
      acc_h1: "Account &",
      acc_h2: "server",
      acc_sub: "Required to upload videos to Neon and comment on community bugs.",
      lbl_name: "Name (for sign up)",
      ph_name: "Your name",
      lbl_email: "Email",
      lbl_pass: "Password (min. 8 characters)",
      btn_login: "Sign in",
      btn_register: "Create account",
      btn_logout: "Sign out",
      btn_change_srv: "Change server address",
      exp_h1: "Public bug",
      exp_h2: "explorer",
      exp_sub: "Search public bugs, watch videos, and comment to help the community solve them.",
      global_hint: "Search pages, reports and comments",
      ph_search: "Search public reports and comments",
      btn_search: "Search",
      btn_report_bug: "Report bug",
      flt_all: "All",
      flt_video: "With video",
      flt_solved: "Solved",
      v_explore: "Explore bugs",
      v_back: "Back to App",
      v_copy_md: "Copy Markdown",
      v_solved: "Solved",
      v_media_title: "Video / image evidence",
      v_media_hint: "Click a comment timestamp below to jump in the video",
      v_steps_title: "Steps to reproduce",
      v_env_title: "Environment",
      v_logs_title: "Logs (redacted)",
      v_comments_title: "Community & help",
      v_comment_auth_hint: "Sign in or create a quick account to comment and help fix this bug:",
      v_comment_lbl: "Write a tip, question, or possible fix",
      v_comment_ph: "e.g. At 0:12 you can see the Content-Type header is missing...",
      v_pin_video: "Pin current video timestamp",
      v_publish_comment: "Post comment",
      v_gate_title: "Restricted access",
      v_gate_desc: "This report is private. Sign in with an authorized account to watch the video and comment.",
      v_gate_btn: "Sign in and view",
      off_sub: "Local mobile mode (offline)",
      off_srv_btn: "Server",
      off_new: "New local report (with video)",
      off_pick: "Choose video / image",
      off_save: "Save on phone (local)",
      off_saved_list: "Reports saved on this phone",
      off_retry: "Retry connection",
      off_change_url: "Change server URL",
      workspace: "Workspace",
      settings: "Settings",
      details: "Bug details",
      per_line: "One per line",
      remove: "Remove",
    },
    es: {
      auto_label: "Automático (país)",
      nav_new: "Nuevo Reporte",
      nav_local: "Guardados",
      nav_cloud: "Mis en el Sitio",
      nav_community: "Comunidad",
      nav_account: "Cuenta y Servidor",
      nav_profile: "Mi Perfil",
      prof_h1: "Personalizar",
      prof_h2: "perfil",
      prof_sub: "Personaliza tu foto, nombre, biografía y sitio web en la comunidad BugBrief.",
      prof_photo: "Foto de perfil",
      prof_photo_hint: "PNG, JPG, WebP o GIF hasta 2 MB",
      prof_upload: "Elegir foto",
      prof_remove: "Quitar foto",
      prof_display_name: "Nombre visible",
      prof_bio: "Biografía",
      prof_bio_ph: "Cuenta un poco sobre ti, tu stack o proyecto...",
      prof_website: "Sitio web / Portafolio",
      prof_website_ph: "https://tusitio.com",
      prof_save: "Guardar perfil",
      prof_login_needed: "Inicia sesión o crea una cuenta para personalizar tu foto, nombre, bio y sitio web.",
      prof_go_login: "Ir a Iniciar sesión / Registro",
      auth_tab_login: "Iniciar sesión",
      auth_tab_register: "Crear cuenta",
      lbl_pass_confirm: "Confirmar contraseña",
      sec_title: "Seguridad de la cuenta",
      lbl_curr_pass: "Contraseña actual",
      lbl_new_pass: "Nueva contraseña (mín. 8 caracteres)",
      btn_change_pass: "Actualizar contraseña",
      btn_logout_all: "Cerrar todas las sesiones",
      new_title_1: "Nuevo",
      new_title_2: "reporte",
      new_sub: "Describe el problema y adjunta evidencias para reproducirlo.",
      redaction_active: "Redacción activa",
      lbl_title: "Título del bug",
      ph_title: "Ej.: El botón guardar falla con error 500",
      lbl_desc: "Explicación del problema",
      ph_desc: "Explica brevemente el contexto y qué ocurre en el video...",
      lbl_expected: "Resultado esperado",
      ph_expected: "Debería guardar y confirmar",
      lbl_actual: "Resultado obtenido",
      ph_actual: "Cargando infinito y error 500",
      lbl_steps: "Pasos para reproducir (1 por línea)",
      ph_steps: "1. Abrir página de pago\n2. Completar formulario\n3. Hacer clic en Confirmar",
      lbl_media: "Evidencias",
      drop_title: "Arrastra o haz clic para adjuntar",
      drop_sub: "MP4, WebM, MOV o imagen",
      btn_record: "Grabar pantalla",
      btn_stop_rec: "Detener grabación",
      btn_pick_file: "Elegir archivo",
      lbl_visibility: "Visibilidad",
      vis_local_t: "Solo local",
      vis_local_d: "Solo en este dispositivo",
      vis_priv_t: "Privado",
      vis_priv_d: "Solo correos autorizados o invitaciones",
      vis_pub_t: "Público",
      vis_pub_d: "Visible para toda la comunidad",
      lbl_allowed: "Correos autorizados (separados por coma)",
      btn_save_local: "Guardar local",
      btn_send_site: "Subir al sitio",
      local_h1: "Guardados en",
      local_h2: "la app",
      local_sub: "Tus reportes y videos almacenados sin conexión en este dispositivo.",
      stat_total: "Total en app",
      stat_videos: "Con video",
      stat_synced: "Sincronizados",
      cloud_h1: "Mis reportes",
      cloud_h2: "online",
      cloud_sub: "Reportes subidos o compartidos contigo en Neon — abre para ver comentarios.",
      acc_h1: "Cuenta y",
      acc_h2: "servidor",
      acc_sub: "Necesaria para subir videos a Neon y comentar bugs de la comunidad.",
      lbl_name: "Nombre (para registrarse)",
      ph_name: "Tu nombre",
      lbl_email: "Correo electrónico",
      lbl_pass: "Contraseña (mín. 8 caracteres)",
      btn_login: "Iniciar sesión",
      btn_register: "Crear cuenta",
      btn_logout: "Cerrar sesión",
      btn_change_srv: "Cambiar dirección del servidor",
      exp_h1: "Base pública de",
      exp_h2: "bugs",
      exp_sub: "Busca bugs públicos, mira los videos y comenta para ayudar a resolverlos.",
      global_hint: "Buscar páginas, informes y comentarios",
      ph_search: "Buscar en informes públicos y comentarios",
      btn_search: "Buscar",
      btn_report_bug: "Reportar bug",
      flt_all: "Todos",
      flt_video: "Con video",
      flt_solved: "Resueltos",
      v_explore: "Explorar bugs",
      v_back: "Volver a la App",
      v_copy_md: "Copiar Markdown",
      v_solved: "Resuelto",
      v_media_title: "Evidencia en video / imagen",
      v_media_hint: "Haz clic en el tiempo de un comentario para saltar en el video",
      v_steps_title: "Pasos para reproducir",
      v_env_title: "Entorno",
      v_logs_title: "Logs (redactados)",
      v_comments_title: "Comunidad y ayuda",
      v_comment_auth_hint: "Inicia sesión o crea una cuenta rápida para comentar y ayudar:",
      v_comment_lbl: "Escribe un consejo, pregunta o posible solución",
      v_comment_ph: "Ej.: En el segundo 0:12 falta el header Content-Type...",
      v_pin_video: "Marcar momento actual del video",
      v_publish_comment: "Publicar comentario",
      v_gate_title: "Acceso restringido",
      v_gate_desc: "Este reporte es privado. Inicia sesión con una cuenta autorizada para ver el video.",
      v_gate_btn: "Entrar y ver",
      off_sub: "Modo local en el móvil (sin conexión)",
      off_srv_btn: "Servidor",
      off_new: "Nuevo reporte local (con video)",
      off_pick: "Elegir video / imagen",
      off_save: "Guardar en el móvil (local)",
      off_saved_list: "Reportes guardados en este móvil",
      off_retry: "Reintentar conexión",
      off_change_url: "Cambiar URL del servidor",
      workspace: "Espacio de trabajo",
      settings: "Configuración",
      details: "Detalles del error",
      per_line: "Uno por línea",
      remove: "Quitar",
    },
    fr: {
      auto_label: "Automatique (pays)",
      nav_new: "Nouveau Rapport",
      nav_local: "Locaux",
      nav_cloud: "Mes Rapports",
      nav_community: "Communauté",
      nav_account: "Compte & Serveur",
      nav_profile: "Mon Profil",
      prof_h1: "Personnaliser",
      prof_h2: "le profil",
      prof_sub: "Personnalisez votre photo, nom, bio et site web affichés dans la communauté BugBrief.",
      prof_photo: "Photo de profil",
      prof_photo_hint: "PNG, JPG, WebP ou GIF jusqu'à 2 Mo",
      prof_upload: "Choisir une photo",
      prof_remove: "Supprimer la photo",
      prof_display_name: "Nom d'affichage",
      prof_bio: "Bio",
      prof_bio_ph: "Parlez un peu de vous, de votre stack ou de votre projet...",
      prof_website: "Site web / Portfolio",
      prof_website_ph: "https://votresite.com",
      prof_save: "Enregistrer le profil",
      prof_login_needed: "Connectez-vous ou créez un compte pour personnaliser votre profil.",
      prof_go_login: "Aller à Connexion / Inscription",
      auth_tab_login: "Connexion",
      auth_tab_register: "Créer un compte",
      lbl_pass_confirm: "Confirmer le mot de passe",
      sec_title: "Sécurité du compte",
      lbl_curr_pass: "Mot de passe actuel",
      lbl_new_pass: "Nouveau mot de passe (min. 8 caractères)",
      btn_change_pass: "Mettre à jour",
      btn_logout_all: "Déconnecter toutes les sessions",
      new_title_1: "Nouveau",
      new_title_2: "rapport",
      new_sub: "Décrivez le problème et ajoutez des pièces jointes pour le reproduire.",
      redaction_active: "Masquage actif",
      lbl_title: "Titre du bug",
      ph_title: "Ex. : Le bouton Enregistrer renvoie une erreur 500",
      lbl_desc: "Description du problème",
      ph_desc: "Expliquez brièvement le contexte et ce qui se passe dans la vidéo...",
      lbl_expected: "Résultat attendu",
      ph_expected: "Devrait enregistrer et confirmer",
      lbl_actual: "Résultat obtenu",
      ph_actual: "Chargement infini et erreur 500",
      lbl_steps: "Étapes pour reproduire (1 par ligne)",
      ph_steps: "1. Ouvrir la page de paiement\n2. Remplir le formulaire\n3. Cliquer sur Confirmer",
      lbl_media: "Pièces jointes",
      drop_title: "Déposez ou cliquez pour joindre",
      drop_sub: "MP4, WebM, MOV ou image",
      btn_record: "Enregistrer l'écran",
      btn_stop_rec: "Arrêter",
      btn_pick_file: "Choisir un fichier",
      lbl_visibility: "Visibilité",
      vis_local_t: "Local uniquement",
      vis_local_d: "Sur cet appareil uniquement",
      vis_priv_t: "Privé",
      vis_priv_d: "E-mails autorisés ou invitation",
      vis_pub_t: "Public",
      vis_pub_d: "Visible par toute la communauté",
      lbl_allowed: "E-mails autorisés (séparés par des virgules)",
      btn_save_local: "Enregistrer local",
      btn_send_site: "Envoyer sur le site",
      local_h1: "Enregistrés",
      local_h2: "localement",
      local_sub: "Vos rapports et vidéos stockés hors ligne sur cet appareil.",
      stat_total: "Total local",
      stat_videos: "Avec vidéo",
      stat_synced: "Synchronisés",
      cloud_h1: "Mes rapports",
      cloud_h2: "en ligne",
      cloud_sub: "Rapports envoyés ou partagés avec vous sur Neon.",
      acc_h1: "Compte &",
      acc_h2: "serveur",
      acc_sub: "Requis pour envoyer des vidéos sur Neon et commenter.",
      lbl_name: "Nom (pour s'inscrire)",
      ph_name: "Votre nom",
      lbl_email: "E-mail",
      lbl_pass: "Mot de passe (min. 8 caractères)",
      btn_login: "Connexion",
      btn_register: "Créer un compte",
      btn_logout: "Déconnexion",
      btn_change_srv: "Modifier l'adresse du serveur",
      exp_h1: "Base publique de",
      exp_h2: "bugs",
      exp_sub: "Recherchez des bugs publics, regardez les vidéos et aidez la communauté.",
      global_hint: "Rechercher des pages, rapports et commentaires",
      ph_search: "Rechercher dans les rapports publics et les commentaires",
      btn_search: "Rechercher",
      btn_report_bug: "Signaler un bug",
      flt_all: "Tous",
      flt_video: "Avec vidéo",
      flt_solved: "Résolus",
      v_explore: "Explorer",
      v_back: "Retour à l'App",
      v_copy_md: "Copier Markdown",
      v_solved: "Résolu",
      v_media_title: "Preuves vidéo / image",
      v_media_hint: "Cliquez sur le temps d'un commentaire pour aller à ce moment",
      v_steps_title: "Étapes pour reproduire",
      v_env_title: "Environnement",
      v_logs_title: "Journaux (masqués)",
      v_comments_title: "Communauté & aide",
      v_comment_auth_hint: "Connectez-vous ou créez un compte pour commenter :",
      v_comment_lbl: "Écrivez une astuce, question ou solution",
      v_comment_ph: "Ex. : À 0:12, l'en-tête Content-Type est manquant...",
      v_pin_video: "Marquer le moment actuel de la vidéo",
      v_publish_comment: "Publier le commentaire",
      v_gate_title: "Accès restreint",
      v_gate_desc: "Ce rapport est privé. Connectez-vous avec un compte autorisé.",
      v_gate_btn: "Se connecter et voir",
      off_sub: "Mode local mobile (hors ligne)",
      off_srv_btn: "Serveur",
      off_new: "Nouveau rapport local (avec vidéo)",
      off_pick: "Choisir vidéo / image",
      off_save: "Enregistrer sur le téléphone",
      off_saved_list: "Rapports enregistrés sur ce téléphone",
      off_retry: "Réessayer",
      off_change_url: "Changer l'URL du serveur",
      workspace: "Espace de travail",
      settings: "Paramètres",
      details: "Détails du bug",
      per_line: "Une par ligne",
      remove: "Retirer",
    },
    de: {
      auto_label: "Automatisch (Land)",
      nav_new: "Neuer Bericht",
      nav_local: "Lokal gespeichert",
      nav_cloud: "Meine Online",
      nav_community: "Community",
      nav_account: "Konto & Server",
      nav_profile: "Mein Profil",
      prof_h1: "Profil",
      prof_h2: "anpassen",
      prof_sub: "Passe dein Foto, deinen Namen, deine Bio und deine Website für die Community an.",
      prof_photo: "Profilfoto",
      prof_photo_hint: "PNG, JPG, WebP oder GIF bis 2 MB",
      prof_upload: "Foto wählen",
      prof_remove: "Foto entfernen",
      prof_display_name: "Anzeigename",
      prof_bio: "Bio",
      prof_bio_ph: "Erzähle kurz über dich, deinen Stack oder dein Projekt...",
      prof_website: "Website / Portfolio",
      prof_website_ph: "https://deineseite.de",
      prof_save: "Profil speichern",
      prof_login_needed: "Melde dich an oder erstelle ein Konto, um Foto, Name, Bio und Website anzupassen.",
      prof_go_login: "Zu Anmeldung / Registrierung",
      auth_tab_login: "Anmelden",
      auth_tab_register: "Konto erstellen",
      lbl_pass_confirm: "Passwort bestätigen",
      sec_title: "Kontosicherheit",
      lbl_curr_pass: "Aktuelles Passwort",
      lbl_new_pass: "Neues Passwort (mind. 8 Zeichen)",
      btn_change_pass: "Passwort ändern",
      btn_logout_all: "Alle Sitzungen beenden",
      new_title_1: "Neuer",
      new_title_2: "Bericht",
      new_sub: "Beschreibe den Fehler und füge Belege hinzu, um ihn nachzustellen.",
      redaction_active: "Schwärzung aktiv",
      lbl_title: "Bug-Titel",
      ph_title: "z. B. Speichern-Button hängt mit Fehler 500",
      lbl_desc: "Problembeschreibung",
      ph_desc: "Beschreibe kurz den Kontext und was im Video passiert...",
      lbl_expected: "Erwartetes Ergebnis",
      ph_expected: "Sollte speichern und bestätigen",
      lbl_actual: "Tatsächliches Ergebnis",
      ph_actual: "Endloser Ladekreis und Fehler 500",
      lbl_steps: "Schritte zur Reproduktion (1 pro Zeile)",
      ph_steps: "1. Checkout öffnen\n2. Formular ausfüllen\n3. Bestätigen klicken",
      lbl_media: "Anhänge",
      drop_title: "Ablegen oder zum Anhängen klicken",
      drop_sub: "MP4, WebM, MOV oder Bild",
      btn_record: "Bildschirm aufnehmen",
      btn_stop_rec: "Stoppen",
      btn_pick_file: "Datei wählen",
      lbl_visibility: "Sichtbarkeit",
      vis_local_t: "Nur lokal",
      vis_local_d: "Nur auf diesem Gerät",
      vis_priv_t: "Privat",
      vis_priv_d: "Nur per Freigabe oder Einladung",
      vis_pub_t: "Öffentlich",
      vis_pub_d: "Für die gesamte Community sichtbar",
      lbl_allowed: "Berechtigte E-Mails (durch Komma getrennt)",
      btn_save_local: "Lokal speichern",
      btn_send_site: "Auf Website senden",
      local_h1: "Lokal in",
      local_h2: "der App",
      local_sub: "Deine offline gespeicherten Berichte und Videos auf diesem Gerät.",
      stat_total: "Gesamt lokal",
      stat_videos: "Mit Video",
      stat_synced: "Synchronisiert",
      cloud_h1: "Meine Online-",
      cloud_h2: "Berichte",
      cloud_sub: "Hochgeladene oder mit dir geteilte Berichte auf Neon.",
      acc_h1: "Konto &",
      acc_h2: "Server",
      acc_sub: "Erforderlich zum Hochladen auf Neon und Kommentieren.",
      lbl_name: "Name (zur Registrierung)",
      ph_name: "Dein Name",
      lbl_email: "E-Mail",
      lbl_pass: "Passwort (mind. 8 Zeichen)",
      btn_login: "Anmelden",
      btn_register: "Konto erstellen",
      btn_logout: "Abmelden",
      btn_change_srv: "Serveradresse ändern",
      exp_h1: "Öffentliche",
      exp_h2: "Bug-Suche",
      exp_sub: "Öffentliche Bugs suchen, Videos ansehen und der Community helfen.",
      global_hint: "Seiten, Berichte und Kommentare suchen",
      ph_search: "Öffentliche Berichte und Kommentare durchsuchen",
      btn_search: "Suchen",
      btn_report_bug: "Bug melden",
      flt_all: "Alle",
      flt_video: "Mit Video",
      flt_solved: "Gelöst",
      v_explore: "Entdecken",
      v_back: "Zurück zur App",
      v_copy_md: "Markdown kopieren",
      v_solved: "Gelöst",
      v_media_title: "Video- / Bildbeweise",
      v_media_hint: "Klicke auf einen Zeitstempel unten, um im Video zu springen",
      v_steps_title: "Schritte zur Reproduktion",
      v_env_title: "Umgebung",
      v_logs_title: "Logs (geschwärzt)",
      v_comments_title: "Community & Hilfe",
      v_comment_auth_hint: "Melde dich an oder erstelle ein Konto zum Kommentieren:",
      v_comment_lbl: "Tipp, Frage oder mögliche Lösung schreiben",
      v_comment_ph: "z. B. Bei 0:12 fehlt der Content-Type Header...",
      v_pin_video: "Aktuellen Video-Zeitstempel markieren",
      v_publish_comment: "Kommentar senden",
      v_gate_title: "Eingeschränkter Zugriff",
      v_gate_desc: "Dieser Bericht ist privat. Melde dich mit einem berechtigten Konto an.",
      v_gate_btn: "Anmelden & ansehen",
      off_sub: "Lokaler Mobilmodus (offline)",
      off_srv_btn: "Server",
      off_new: "Neuer lokaler Bericht (mit Video)",
      off_pick: "Video / Bild wählen",
      off_save: "Auf dem Handy speichern",
      off_saved_list: "Auf diesem Handy gespeicherte Berichte",
      off_retry: "Erneut verbinden",
      off_change_url: "Server-URL ändern",
      workspace: "Arbeitsbereich",
      settings: "Einstellungen",
      details: "Fehlerdetails",
      per_line: "Pro Zeile ein Schritt",
      remove: "Entfernen",
    },
    it: {
      auto_label: "Automatico (paese)",
      nav_new: "Nuovo Report",
      nav_local: "Salvati nell'App",
      nav_cloud: "I miei Online",
      nav_community: "Community",
      nav_account: "Account & Server",
      nav_profile: "Il mio Profilo",
      prof_h1: "Personalizza",
      prof_h2: "profilo",
      prof_sub: "Personalizza foto, nome, bio e sito web mostrati nella community BugBrief.",
      prof_photo: "Foto profilo",
      prof_photo_hint: "PNG, JPG, WebP o GIF fino a 2 MB",
      prof_upload: "Scegli foto",
      prof_remove: "Rimuovi foto",
      prof_display_name: "Nome visualizzato",
      prof_bio: "Bio",
      prof_bio_ph: "Racconta qualcosa su di te, il tuo stack o progetto...",
      prof_website: "Sito web / Portfolio",
      prof_website_ph: "https://tuosito.it",
      prof_save: "Salva profilo",
      prof_login_needed: "Accedi o crea un account per personalizzare foto, nome, bio e sito web.",
      prof_go_login: "Vai a Accesso / Registrazione",
      auth_tab_login: "Accedi",
      auth_tab_register: "Crea account",
      lbl_pass_confirm: "Conferma password",
      sec_title: "Sicurezza account",
      lbl_curr_pass: "Password attuale",
      lbl_new_pass: "Nuova password (min. 8 caratteri)",
      btn_change_pass: "Aggiorna password",
      btn_logout_all: "Disconnetti tutte le sessioni",
      new_title_1: "Nuovo",
      new_title_2: "report",
      new_sub: "Descrivi il problema e allega file per aiutare a riprodurlo.",
      redaction_active: "Oscuramento attivo",
      lbl_title: "Titolo del bug",
      ph_title: "Es.: Il pulsante Salva si blocca con errore 500",
      lbl_desc: "Descrizione del problema",
      ph_desc: "Spiega brevemente il contesto e cosa succede nel video...",
      lbl_expected: "Risultato atteso",
      ph_expected: "Dovrebbe salvare e confermare",
      lbl_actual: "Risultato ottenuto",
      ph_actual: "Caricamento infinito ed errore 500",
      lbl_steps: "Passaggi per riprodurre (1 per riga)",
      ph_steps: "1. Aprire il checkout\n2. Compilare il modulo\n3. Cliccare Conferma",
      lbl_media: "Allegati",
      drop_title: "Trascina o clicca per allegare",
      drop_sub: "MP4, WebM, MOV o immagine",
      btn_record: "Registra schermo",
      btn_stop_rec: "Ferma",
      btn_pick_file: "Scegli file",
      lbl_visibility: "Visibilità",
      vis_local_t: "Solo locale",
      vis_local_d: "Solo su questo dispositivo",
      vis_priv_t: "Privato",
      vis_priv_d: "Solo email autorizzate o invito",
      vis_pub_t: "Pubblico",
      vis_pub_d: "Visibile a tutta la community",
      lbl_allowed: "E-mail autorizzate (separate da virgola)",
      btn_save_local: "Salva locale",
      btn_send_site: "Invia al sito",
      local_h1: "Salvati",
      local_h2: "nell'app",
      local_sub: "I tuoi report e video salvati offline su questo dispositivo.",
      stat_total: "Totale locale",
      stat_videos: "Con video",
      stat_synced: "Sincronizzati",
      cloud_h1: "I miei report",
      cloud_h2: "online",
      cloud_sub: "Report caricati o condivisi con te su Neon.",
      acc_h1: "Account &",
      acc_h2: "server",
      acc_sub: "Necessario per caricare video su Neon e commentare.",
      lbl_name: "Nome (per registrarsi)",
      ph_name: "Il tuo nome",
      lbl_email: "E-mail",
      lbl_pass: "Password (min. 8 caratteri)",
      btn_login: "Accedi",
      btn_register: "Crea account",
      btn_logout: "Esci",
      btn_change_srv: "Cambia indirizzo server",
      exp_h1: "Archivio pubblico",
      exp_h2: "bug",
      exp_sub: "Cerca bug pubblici, guarda i video e aiuta la community a risolverli.",
      global_hint: "Cerca pagine, report e commenti",
      ph_search: "Cerca nei report pubblici e nei commenti",
      btn_search: "Cerca",
      btn_report_bug: "Segnala bug",
      flt_all: "Tutti",
      flt_video: "Con video",
      flt_solved: "Risolti",
      v_explore: "Esplora bug",
      v_back: "Torna all'App",
      v_copy_md: "Copia Markdown",
      v_solved: "Risolto",
      v_media_title: "Prove video / immagine",
      v_media_hint: "Clicca sul minutaggio di un commento per saltare nel video",
      v_steps_title: "Passaggi per riprodurre",
      v_env_title: "Ambiente",
      v_logs_title: "Log (oscurati)",
      v_comments_title: "Community & aiuto",
      v_comment_auth_hint: "Accedi o crea un account per commentare e aiutare:",
      v_comment_lbl: "Scrivi un consiglio, domanda o possibile soluzione",
      v_comment_ph: "Es.: Al secondo 0:12 manca l'header Content-Type...",
      v_pin_video: "Segna il momento attuale del video",
      v_publish_comment: "Pubblica commento",
      v_gate_title: "Accesso riservato",
      v_gate_desc: "Questo report è privato. Accedi con un account autorizzato.",
      v_gate_btn: "Accedi e guarda",
      off_sub: "Modalità locale mobile (offline)",
      off_srv_btn: "Server",
      off_new: "Nuovo report locale (con video)",
      off_pick: "Scegli video / immagine",
      off_save: "Salva sul telefono",
      off_saved_list: "Report salvati su questo telefono",
      off_retry: "Riprova connessione",
      off_change_url: "Cambia URL server",
      workspace: "Area di lavoro",
      settings: "Impostazioni",
      details: "Dettagli del bug",
      per_line: "Uno per riga",
      remove: "Rimuovi",
    },
    ja: {
      auto_label: "自動（国・地域）",
      nav_new: "新規レポート",
      nav_local: "ローカル保存",
      nav_cloud: "自分の投稿",
      nav_community: "コミュニティ",
      nav_account: "アカウント・サーバー",
      nav_profile: "プロフィール",
      prof_h1: "アカウント",
      prof_h2: "設定",
      prof_sub: "コミュニティで表示される写真・名前・自己紹介・Webサイトをカスタマイズします。",
      prof_photo: "プロフィール写真",
      prof_photo_hint: "PNG / JPG / WebP / GIF（最大 2 MB）",
      prof_upload: "写真を選択",
      prof_remove: "写真を削除",
      prof_display_name: "表示名",
      prof_bio: "自己紹介（Bio）",
      prof_bio_ph: "あなたのスキルやプロジェクトについて入力してください...",
      prof_website: "Webサイト / ポートフォリオ",
      prof_website_ph: "https://yoursite.com",
      prof_save: "プロフィールを保存",
      prof_login_needed: "写真・名前・自己紹介・サイトを編集するにはログインまたはアカウント作成が必要です。",
      prof_go_login: "ログイン / 登録へ",
      auth_tab_login: "ログイン",
      auth_tab_register: "アカウント作成",
      lbl_pass_confirm: "パスワード（確認）",
      sec_title: "アカウントセキュリティ",
      lbl_curr_pass: "現在のパスワード",
      lbl_new_pass: "新しいパスワード（8文字以上）",
      btn_change_pass: "パスワードを更新",
      btn_logout_all: "すべてのセッションを終了",
      new_title_1: "新規",
      new_title_2: "レポート",
      new_sub: "問題を説明し、再現に役立つ画像や動画を添付してください。",
      redaction_active: "自動マスク有効",
      lbl_title: "バグのタイトル",
      ph_title: "例：保存ボタンでエラー500が発生する",
      lbl_desc: "問題の説明",
      ph_desc: "状況や動画で起きていることを簡潔に説明してください...",
      lbl_expected: "期待される結果",
      ph_expected: "正常に保存・確定される",
      lbl_actual: "実際の結果",
      ph_actual: "読み込みが止まらずエラー500",
      lbl_steps: "再現手順（1行に1つ）",
      ph_steps: "1. 決済ページを開く\n2. フォームを入力する\n3. 確定をクリックする",
      lbl_media: "添付ファイル",
      drop_title: "ドロップまたはクリックして添付",
      drop_sub: "MP4、WebM、MOV または画像",
      btn_record: "画面を録画",
      btn_stop_rec: "録画停止",
      btn_pick_file: "ファイルを選択",
      lbl_visibility: "公開範囲",
      vis_local_t: "ローカルのみ",
      vis_local_d: "この端末のみ",
      vis_priv_t: "非公開",
      vis_priv_d: "許可したメールまたは招待のみ",
      vis_pub_t: "公開",
      vis_pub_d: "コミュニティ全体に公開",
      lbl_allowed: "許可するメールアドレス（カンマ区切り）",
      btn_save_local: "ローカル保存",
      btn_send_site: "サイトへ送信",
      local_h1: "アプリ内",
      local_h2: "保存済み",
      local_sub: "この端末にオフライン保存されたレポートと動画。",
      stat_total: "保存合計",
      stat_videos: "動画あり",
      stat_synced: "同期済み",
      cloud_h1: "オンライン",
      cloud_h2: "レポート",
      cloud_sub: "Neonに送信・共有されたレポート一覧。",
      acc_h1: "アカウント・",
      acc_h2: "サーバー",
      acc_sub: "Neonへの動画送信やコミュニティでのコメントに必要です。",
      lbl_name: "名前（新規登録用）",
      ph_name: "あなたの名前",
      lbl_email: "メールアドレス",
      lbl_pass: "パスワード（8文字以上）",
      btn_login: "ログイン",
      btn_register: "アカウント作成",
      btn_logout: "ログアウト",
      btn_change_srv: "サーバーURLを変更",
      exp_h1: "公開バグ",
      exp_h2: "検索",
      exp_sub: "公開バグを検索し、動画を見てコメントで解決をサポートしましょう。",
      global_hint: "ページ、レポート、コメントを検索",
      ph_search: "公開レポートやコメントを検索",
      btn_search: "検索",
      btn_report_bug: "バグを報告",
      flt_all: "すべて",
      flt_video: "動画あり",
      flt_solved: "解決済み",
      v_explore: "バグを探す",
      v_back: "アプリへ戻る",
      v_copy_md: "Markdownコピー",
      v_solved: "解決済み",
      v_media_title: "動画・画像の証拠",
      v_media_hint: "下のコメントの時間バッジをクリックすると動画の該当秒にジャンプします",
      v_steps_title: "再現手順",
      v_env_title: "環境情報",
      v_logs_title: "ログ（マスク済み）",
      v_comments_title: "コミュニティ・コメント",
      v_comment_auth_hint: "コメントしてバグ解決を手伝うにはログインまたは登録してください：",
      v_comment_lbl: "ヒント・質問・解決策を入力",
      v_comment_ph: "例：0:12の時点でContent-Typeヘッダーが不足しています...",
      v_pin_video: "現在の動画の再生位置を紐付ける",
      v_publish_comment: "コメントを投稿",
      v_gate_title: "アクセス制限",
      v_gate_desc: "このレポートは非公開です。許可されたアカウントでログインしてください。",
      v_gate_btn: "ログインして表示",
      off_sub: "モバイルローカルモード（オフライン）",
      off_srv_btn: "サーバー",
      off_new: "新規ローカルレポート（動画付き）",
      off_pick: "動画・画像を選択",
      off_save: "スマホに保存（ローカル）",
      off_saved_list: "このスマホに保存されたレポート",
      off_retry: "再接続",
      off_change_url: "サーバーURLを変更",
      workspace: "ワークスペース",
      settings: "設定",
      details: "バグの詳細",
      per_line: "1 行に 1 つ",
      remove: "削除",
    },
  };

  const supported = (code) => Object.prototype.hasOwnProperty.call(DICT, code);
  const locales = () => navigator.languages?.length ? navigator.languages : [navigator.language || "pt-BR"];
  let sessionPref = "auto";

  function detectAutoLang() {
    const match = locales().map(locale => locale.toLowerCase().split("-")[0]).find(supported);
    return match || "en";
  }

  function detectCountryTag() {
    const locale = locales()[0] || "pt-BR";
    try {
      return new Intl.Locale(locale).maximize().region || "—";
    } catch {
      return locale.split("-").find((part, i) => i > 0 && /^[A-Za-z]{2}$/.test(part))?.toUpperCase() || "—";
    }
  }

  function getSavedPref() {
    let pref = sessionPref;
    try { pref = localStorage.getItem("bugbrief_lang") || sessionPref; } catch {}
    return pref === "auto" || supported(pref) ? pref : "auto";
  }

  function savePref(pref) {
    sessionPref = pref;
    try { localStorage.setItem("bugbrief_lang", pref); } catch {}
  }

  function getActiveLang() {
    const pref = getSavedPref();
    return pref === "auto" ? detectAutoLang() : pref;
  }

  window.bbT = function (key) {
    const lang = getActiveLang();
    return (DICT[lang] && DICT[lang][key]) || DICT.pt[key] || key;
  };

  function applyTranslations() {
    const lang = getActiveLang();
    document.documentElement.lang = lang;
    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const k = el.getAttribute("data-i18n");
      if (k) el.textContent = window.bbT(k);
    });
    document.querySelectorAll("[data-i18n-ph]").forEach((el) => {
      const k = el.getAttribute("data-i18n-ph");
      if (k) el.setAttribute("placeholder", window.bbT(k));
    });
    renderPickers();
  }

  function renderPickers() {
    const pref = getSavedPref();
    const active = getActiveLang();
    const country = detectCountryTag();
    const activeMeta = LANGS.find((l) => l.code === active) || LANGS[0];

    document.querySelectorAll("[data-lang-picker]").forEach((host) => {
      const openUp = host.getAttribute("data-lang-picker") === "up";
      host.innerHTML = "";
      const wrap = document.createElement("div");
      wrap.className = "lang-wrap";

      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "lang-trigger";
      btn.setAttribute("aria-expanded", "false");
      btn.setAttribute("aria-label", activeMeta.label);
      btn.innerHTML = '<svg viewBox="0 0 24 24" width="14" height="14" style="flex-shrink:0"><path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M3 12h5m-5 0a9 9 0 0 0 9 9m-9-9a9 9 0 0 1 9-9m-4 9h8m-8 0c0 4.97 1.79 9 4 9m-4-9c0-4.97 1.79-9 4-9m4 9h5m-5 0c0-4.97-1.79-9-4-9m4 9c0 4.97-1.79 9-4 9m9-9a9 9 0 0 0-9-9m9 9a9 9 0 0 1-9 9"/></svg><span>' + activeMeta.tag + '</span>';

      const menu = document.createElement("div");
      menu.className = "lang-menu hidden" + (openUp ? " up" : "");

      const autoBtn = document.createElement("button");
      autoBtn.type = "button";
      autoBtn.setAttribute("aria-pressed", String(pref === "auto"));
      autoBtn.className = "lang-auto" + (pref === "auto" ? " active" : "");
      const autoLbl = document.createElement("span");
      autoLbl.textContent = window.bbT("auto_label") + " (" + country + ")";
      autoBtn.appendChild(autoLbl);
      if (pref === "auto") {
        autoBtn.insertAdjacentHTML("beforeend", '<svg viewBox="0 0 24 24" width="14" height="14"><path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="m4 12l4.95 4.95L19.557 6.343"/></svg>');
      }
      autoBtn.addEventListener("click", () => {
        savePref("auto");
        menu.classList.add("hidden");
        applyTranslations();
        host.querySelector(".lang-trigger").focus();
      });
      menu.appendChild(autoBtn);

      const sep = document.createElement("div");
      sep.className = "lang-sep";
      menu.appendChild(sep);

      LANGS.forEach((l) => {
        const opt = document.createElement("button");
        opt.type = "button";
        const isSel = pref === l.code || (pref === "auto" && active === l.code);
        opt.className = "lang-opt" + (isSel ? " active" : "");
        opt.setAttribute("aria-pressed", String(pref === l.code));
        opt.innerHTML =
          '<span>' + l.label + '</span>' +
          '<span style="display:inline-flex;align-items:center;gap:6px;"><span class="lang-code">' + l.tag + '</span>' +
          (isSel ? '<svg viewBox="0 0 24 24" width="14" height="14"><path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="m4 12l4.95 4.95L19.557 6.343"/></svg>' : '') +
          '</span>';
        opt.addEventListener("click", () => {
          savePref(l.code);
          menu.classList.add("hidden");
          applyTranslations();
          host.querySelector(".lang-trigger").focus();
        });
        menu.appendChild(opt);
      });

      btn.addEventListener("click", (e) => {
        e.stopPropagation();
        closePickers(menu);
        const hidden = menu.classList.toggle("hidden");
        btn.setAttribute("aria-expanded", String(!hidden));
      });

      wrap.append(btn, menu);
      host.appendChild(wrap);
    });
  }

  function closePickers(except) {
    document.querySelectorAll(".lang-menu").forEach(menu => {
      if (menu === except) return;
      menu.classList.add("hidden");
      menu.previousElementSibling.setAttribute("aria-expanded", "false");
    });
  }
  document.addEventListener("click", () => closePickers());
  document.addEventListener("keydown", e => {
    if (e.key !== "Escape") return;
    const open = document.querySelector(".lang-menu:not(.hidden)");
    if (!open) return;
    e.stopPropagation();
    closePickers();
    open.previousElementSibling.focus();
  }, true);

  window.addEventListener("languagechange", applyTranslations);
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", applyTranslations);
  } else {
    applyTranslations();
  }
})();
</script>
"##;
