package dev.bugbrief.mobile;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Color;
import android.net.Uri;
import android.os.Bundle;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.JavascriptInterface;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

public class MainActivity extends Activity {

    private static final String PREFS = "bugbrief_mobile_prefs";
    private static final String KEY_SERVER_URL = "server_url";
    private static final String KEY_OFFLINE_ONLY = "offline_only";
    // Pre-filled with local Wi-Fi server default; editable anytime inside the app.
    private static final String DEFAULT_SERVER_URL = "http://192.168.3.45:8787";
    private static final String OFFLINE_ASSET_URL = "file:///android_asset/offline_app.html";
    private static final int FILE_CHOOSER_REQ = 1001;

    private WebView webView;
    private FrameLayout rootLayout;
    private View customVideoView;
    private WebChromeClient.CustomViewCallback customViewCallback;
    private ValueCallback<Uri[]> filePathCallback;

    @SuppressLint("SetJavaScriptEnabled")
    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        rootLayout = new FrameLayout(this);
        rootLayout.setBackgroundColor(Color.parseColor("#0c0e10"));

        webView = new WebView(this);
        webView.setBackgroundColor(Color.parseColor("#0c0e10"));
        rootLayout.addView(webView, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
        ));
        setContentView(rootLayout);

        WebSettings ws = webView.getSettings();
        ws.setJavaScriptEnabled(true);
        ws.setDomStorageEnabled(true);
        ws.setDatabaseEnabled(true);
        ws.setAllowFileAccess(false);
        ws.setAllowFileAccessFromFileURLs(false);
        ws.setAllowUniversalAccessFromFileURLs(false);
        ws.setAllowContentAccess(true);
        ws.setMediaPlaybackRequiresUserGesture(false);
        ws.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        ws.setUserAgentString(ws.getUserAgentString() + " BugBriefAndroid/0.1.0");

        webView.addJavascriptInterface(new AndroidBridge(), "BugBriefAndroid");

        webView.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                Uri uri = request != null ? request.getUrl() : null;
                return handleNavigation(uri);
            }

            @SuppressWarnings("deprecation")
            @Override
            public boolean shouldOverrideUrlLoading(WebView view, String url) {
                return handleNavigation(url != null ? Uri.parse(url) : null);
            }

            @Override
            public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
                if (request != null && request.isForMainFrame()) {
                    String failing = request.getUrl() != null ? request.getUrl().toString() : "";
                    if (!failing.startsWith("file:///android_asset/")) {
                        view.loadUrl(OFFLINE_ASSET_URL + "?unreachable=" + Uri.encode(getServerUrl()));
                    }
                }
            }
        });

        webView.setWebChromeClient(new WebChromeClient() {
            @Override
            public boolean onShowFileChooser(
                    WebView webView,
                    ValueCallback<Uri[]> filePathCallback,
                    FileChooserParams fileChooserParams
            ) {
                if (MainActivity.this.filePathCallback != null) {
                    MainActivity.this.filePathCallback.onReceiveValue(null);
                }
                MainActivity.this.filePathCallback = filePathCallback;

                Intent intent = new Intent(Intent.ACTION_GET_CONTENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                String[] accept = fileChooserParams != null ? fileChooserParams.getAcceptTypes() : null;
                boolean imageOnly = accept != null && accept.length > 0;
                if (imageOnly) {
                    for (String t : accept) {
                        if (t != null && !t.isEmpty() && !t.startsWith("image/")) {
                            imageOnly = false;
                            break;
                        }
                    }
                }
                if (imageOnly) {
                    intent.setType("image/*");
                    intent.putExtra(Intent.EXTRA_MIME_TYPES, new String[]{"image/png", "image/jpeg", "image/webp", "image/gif"});
                } else {
                    intent.setType("*/*");
                    intent.putExtra(Intent.EXTRA_MIME_TYPES, new String[]{"video/*", "image/*"});
                }

                try {
                    startActivityForResult(
                            Intent.createChooser(intent, "Selecionar vídeo ou imagem"),
                            FILE_CHOOSER_REQ
                    );
                } catch (Exception e) {
                    MainActivity.this.filePathCallback = null;
                    Toast.makeText(MainActivity.this, "Não foi possível abrir o seletor de arquivos.", Toast.LENGTH_SHORT).show();
                    return false;
                }
                return true;
            }

            @Override
            public void onShowCustomView(View view, CustomViewCallback callback) {
                if (customVideoView != null) {
                    callback.onCustomViewHidden();
                    return;
                }
                customVideoView = view;
                customViewCallback = callback;
                webView.setVisibility(View.GONE);
                rootLayout.addView(customVideoView, new FrameLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        Gravity.CENTER
                ));
            }

            @Override
            public void onHideCustomView() {
                if (customVideoView == null) return;
                rootLayout.removeView(customVideoView);
                customVideoView = null;
                if (customViewCallback != null) {
                    customViewCallback.onCustomViewHidden();
                    customViewCallback = null;
                }
                webView.setVisibility(View.VISIBLE);
            }
        });

        loadInitialPage();
    }

    private static boolean isPrivateOrLoopbackHost(String host) {
        if (host == null) return false;
        String h = host.trim().toLowerCase();
        if (h.equals("localhost") || h.equals("127.0.0.1") || h.equals("::1") || h.equals("[::1]")) {
            return true;
        }
        String[] parts = h.split("\\.");
        if (parts.length == 4) {
            try {
                int a = Integer.parseInt(parts[0]);
                int b = Integer.parseInt(parts[1]);
                int c = Integer.parseInt(parts[2]);
                int d = Integer.parseInt(parts[3]);
                if (a < 0 || a > 255 || b < 0 || b > 255 || c < 0 || c > 255 || d < 0 || d > 255) {
                    return false;
                }
                if (a == 10 || a == 127) return true;
                if (a == 192 && b == 168) return true;
                if (a == 172 && b >= 16 && b <= 31) return true;
            } catch (NumberFormatException ignored) {
                return false;
            }
        }
        return false;
    }

    private static boolean isAllowedServerUrl(String rawUrl) {
        if (rawUrl == null || rawUrl.trim().isEmpty()) return false;
        Uri uri = Uri.parse(rawUrl.trim());
        String scheme = uri.getScheme() != null ? uri.getScheme().toLowerCase() : "";
        String host = uri.getHost();
        if (host == null || host.trim().isEmpty()) return false;
        if ("https".equals(scheme)) {
            return true;
        }
        if ("http".equals(scheme)) {
            return isPrivateOrLoopbackHost(host);
        }
        return false;
    }

    private boolean handleNavigation(Uri uri) {
        if (uri == null) return true;
        String full = uri.toString();
        if (full.startsWith("file:///android_asset/")) {
            return false;
        }
        String scheme = uri.getScheme() != null ? uri.getScheme().toLowerCase() : "";
        if (!"http".equals(scheme) && !"https".equals(scheme)) {
            // Block javascript:, file:, content:, intent:, etc.
            return true;
        }
        Uri configured = Uri.parse(getServerUrl());
        String cfgScheme = configured.getScheme() != null ? configured.getScheme().toLowerCase() : "";
        String cfgHost = configured.getHost() != null ? configured.getHost().toLowerCase() : "";
        int cfgPort = configured.getPort();
        String navHost = uri.getHost() != null ? uri.getHost().toLowerCase() : "";
        int navPort = uri.getPort();
        if (scheme.equals(cfgScheme) && navHost.equals(cfgHost) && navPort == cfgPort && isAllowedServerUrl(getServerUrl())) {
            return false;
        }
        // Open external http/https links outside the privileged WebView bridge
        try {
            Intent external = new Intent(Intent.ACTION_VIEW, uri);
            startActivity(external);
        } catch (Exception ignored) {
        }
        return true;
    }

    private String getServerUrl() {
        SharedPreferences prefs = getSharedPreferences(PREFS, MODE_PRIVATE);
        String url = prefs.getString(KEY_SERVER_URL, DEFAULT_SERVER_URL);
        if (!isAllowedServerUrl(url)) {
            return DEFAULT_SERVER_URL;
        }
        return url;
    }

    private boolean isOfflineOnly() {
        SharedPreferences prefs = getSharedPreferences(PREFS, MODE_PRIVATE);
        return prefs.getBoolean(KEY_OFFLINE_ONLY, false);
    }

    private void loadInitialPage() {
        if (isOfflineOnly()) {
            webView.loadUrl(OFFLINE_ASSET_URL);
        } else {
            String base = getServerUrl().replaceAll("/+$", "");
            webView.loadUrl(base + "/app");
        }
    }

    private void showServerDialog() {
        runOnUiThread(() -> {
            LinearLayout box = new LinearLayout(this);
            box.setOrientation(LinearLayout.VERTICAL);
            int pad = (int) (20 * getResources().getDisplayMetrics().density);
            box.setPadding(pad, pad, pad, pad);

            TextView hint = new TextView(this);
            hint.setText("Use o endereço da sua rede Wi-Fi ou uma URL com HTTPS para acessar o servidor pela internet.");
            hint.setTextColor(Color.parseColor("#ced2d3"));
            hint.setTextSize(14f);
            hint.setPadding(0, 0, 0, pad / 2);
            box.addView(hint);

            EditText input = new EditText(this);
            input.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
            input.setSingleLine(true);
            input.setTextSize(16f);
            input.setText(getServerUrl());
            input.setTextColor(Color.WHITE);
            box.addView(input);

            new AlertDialog.Builder(this, R.style.BugBriefDialog)
                    .setTitle("Servidor BugBrief")
                    .setView(box)
                    .setPositiveButton("Conectar", (d, w) -> {
                        String url = input.getText().toString().trim();
                        if (!url.startsWith("http://") && !url.startsWith("https://")) {
                            String candidateHost = url.split("[/:]")[0];
                            url = (isPrivateOrLoopbackHost(candidateHost) ? "http://" : "https://") + url;
                        }
                        if (!isAllowedServerUrl(url)) {
                            Toast.makeText(
                                    MainActivity.this,
                                    "URL bloqueada por segurança: use https:// para servidores na internet (http:// só é permitido na rede Wi-Fi local).",
                                    Toast.LENGTH_LONG
                            ).show();
                            return;
                        }
                        getSharedPreferences(PREFS, MODE_PRIVATE).edit()
                                .putString(KEY_SERVER_URL, url)
                                .putBoolean(KEY_OFFLINE_ONLY, false)
                                .apply();
                        loadInitialPage();
                    })
                    .setNeutralButton("Modo local", (d, w) -> {
                        getSharedPreferences(PREFS, MODE_PRIVATE).edit()
                                .putBoolean(KEY_OFFLINE_ONLY, true)
                                .apply();
                        webView.loadUrl(OFFLINE_ASSET_URL);
                    })
                    .setNegativeButton("Cancelar", null)
                    .show();
        });
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == FILE_CHOOSER_REQ && filePathCallback != null) {
            Uri[] results = null;
            if (resultCode == Activity.RESULT_OK && data != null && data.getData() != null) {
                results = new Uri[]{data.getData()};
            }
            filePathCallback.onReceiveValue(results);
            filePathCallback = null;
        }
    }

    @Override
    public void onBackPressed() {
        if (customVideoView != null) {
            webView.getWebChromeClient().onHideCustomView();
            return;
        }
        if (webView != null && webView.canGoBack()) {
            webView.goBack();
            return;
        }
        super.onBackPressed();
    }

    public class AndroidBridge {
        @JavascriptInterface
        public String getServerUrl() {
            return MainActivity.this.getServerUrl();
        }

        @JavascriptInterface
        public void openServerSettings() {
            showServerDialog();
        }

        @JavascriptInterface
        public void retryServer() {
            runOnUiThread(() -> {
                getSharedPreferences(PREFS, MODE_PRIVATE).edit()
                        .putBoolean(KEY_OFFLINE_ONLY, false)
                        .apply();
                loadInitialPage();
            });
        }
    }
}
