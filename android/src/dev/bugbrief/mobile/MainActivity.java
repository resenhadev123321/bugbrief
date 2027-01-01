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
import java.net.URI;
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
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.URL;
import javax.net.ssl.HttpsURLConnection;
import org.json.JSONObject;
import java.nio.charset.StandardCharsets;

public class MainActivity extends Activity {

    private static final String PREFS = "bugbrief_mobile_prefs";
    private static final String KEY_SERVER_URL = "server_url";
    private static final String KEY_OFFLINE_ONLY = "offline_only";
    private static final String DEFAULT_SERVER_URL = "";
    private static final String OFFLINE_ASSET_URL = "file:///android_asset/offline_app.html";
    private static final int FILE_CHOOSER_REQ = 1001;

    private WebView webView;
    private FrameLayout rootLayout;
    private View customVideoView;
    private WebChromeClient.CustomViewCallback customViewCallback;
    private ValueCallback<Uri[]> filePathCallback;
    private final Object updateLock = new Object();
    private boolean updateInProgress;
    private long updateLastCheck;
    private String updateResponse = "null";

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
        ws.setMediaPlaybackRequiresUserGesture(false);
        ws.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        ws.setUserAgentString(ws.getUserAgentString() + " BugBriefAndroid/" + installedVersion());

        ws.setJavaScriptCanOpenWindowsAutomatically(false);
        ws.setAllowContentAccess(false);

        webView.setWebViewClient(new WebViewClient() {
            @Override
            public void onPageFinished(WebView view, String url) {
                super.onPageFinished(view, url);
                // Use bundled updater code and the APK's version, even on a remote server.
                if (url != null && url.equals(view.getUrl()) && isUpdaterPage(url)) {
                    injectUpdater(view);
                }
            }

            @Override
            public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                Uri uri = request != null ? request.getUrl() : null;
                if (request == null || !request.isForMainFrame()) return true;
                if (uri != null && "bugbrief".equals(uri.getScheme())) {
                    if (!isUpdaterPage(view.getUrl())) return true;
                    String action = uri.toString();
                    if ("bugbrief://updates".equals(action)) requestReleaseMetadata();
                    if (request.hasGesture()) {
                        if ("bugbrief://settings".equals(action)) showServerDialog();
                        if ("bugbrief://retry".equals(action) && view.getUrl().startsWith(OFFLINE_ASSET_URL)) {
                            getSharedPreferences(PREFS, MODE_PRIVATE).edit().putBoolean(KEY_OFFLINE_ONLY, false).apply();
                            loadInitialPage();
                        }
                    }
                    return true;
                }
                return handleNavigation(uri, request.hasGesture());
            }

            @SuppressWarnings("deprecation")
            @Override
            public boolean shouldOverrideUrlLoading(WebView view, String url) {
                return handleNavigation(url != null ? Uri.parse(url) : null, false);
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
        try {
            URI address = new URI(rawUrl);
            String host = address.getHost();
            if (host == null || address.getRawUserInfo() != null || address.getRawQuery() != null
                || address.getRawFragment() != null || address.getPort() == 0 || address.getPort() > 65535
                || !(address.getRawPath().isEmpty() || "/".equals(address.getRawPath()))) return false;
            return "https".equals(address.getScheme())
                || ("http".equals(address.getScheme()) && isPrivateOrLoopbackHost(host));
        } catch (Exception invalid) {
            return false;
        }
    }

    private boolean sameServer(Uri page) {
        String configured = getServerUrl();
        if (configured.isEmpty()) return false;
        Uri origin = Uri.parse(configured);
        return origin.getScheme().equals(page.getScheme())
            && origin.getEncodedAuthority().equalsIgnoreCase(page.getEncodedAuthority());
    }

    private boolean handleNavigation(Uri uri, boolean gesture) {
        if (uri == null) return true;
        if (sameServer(uri)) return false;
        if (!gesture || !"https".equals(uri.getScheme()) || uri.getHost() == null
                || uri.getUserInfo() != null) return true;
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

    private String installedVersion() {
        try {
            String version = getPackageManager().getPackageInfo(getPackageName(), 0).versionName;
            return version != null && version.matches("[0-9]+\\.[0-9]+\\.[0-9]+") ? version : "";
        } catch (Exception e) {
            return "";
        }
    }

    private boolean isUpdaterPage(String url) {
        if (url == null) return false;
        Uri page = Uri.parse(url);
        if ("file".equals(page.getScheme())) {
            return "/android_asset/offline_app.html".equals(page.getPath());
        }
        return sameServer(page) && "/app".equals(page.getPath());
    }

    private void injectUpdater(WebView view) {
        String version = installedVersion();
        if (version.isEmpty()) return;
        try (InputStream input = getAssets().open("ui/updater.js");
             ByteArrayOutputStream output = new ByteArrayOutputStream()) {
            byte[] buffer = new byte[8192];
            int len;
            while ((len = input.read(buffer)) != -1) output.write(buffer, 0, len);
            String script = new String(output.toByteArray(), StandardCharsets.UTF_8);
            // Expose only fixed actions in the main document, never a Java object in frames.
            String actions = "(function(){if(window.BugBriefAndroid)return;"
                + "window.BugBriefAndroid={openServerSettings:()=>location.href='bugbrief://settings',"
                + "retryServer:()=>location.href='bugbrief://retry',"
                + "requestUpdateRelease:()=>location.href='bugbrief://updates'};"
                + "for(const id of ['android-cfg-btn','android-server-card'])document.getElementById(id)?.classList.remove('hidden');"
                + "for(const id of ['android-cfg-btn','android-cfg-btn-2'])document.getElementById(id)?.addEventListener('click',window.BugBriefAndroid.openServerSettings);"
                + "})();";
            view.evaluateJavascript(actions + script + "\nwindow.BugBriefUpdater.mount({version:'" +
                version + "',platform:'android'});", null);
        } catch (Exception ignored) {
            // Update errors must never prevent the offline app from opening.
        }
    }

    private void deliverUpdateRelease(String response) {
        runOnUiThread(() -> {
            if (webView != null && isUpdaterPage(webView.getUrl())) {
                webView.evaluateJavascript("window.dispatchEvent(new CustomEvent('bugbrief-update-release',{detail:"
                    + JSONObject.quote(response) + "}));", null);
            }
        });
    }

    private void requestReleaseMetadata() {
        synchronized (updateLock) {
            if (updateInProgress) return;
            // Bound requests from the WebView bridge, including a configured remote server.
            if (System.currentTimeMillis() - updateLastCheck < 15000) {
                deliverUpdateRelease(updateResponse);
                return;
            }
            updateInProgress = true;
        }
        new Thread(() -> {
            String result = "null";
            HttpsURLConnection connection = null;
            try {
                connection = (HttpsURLConnection) new URL(
                    "https://api.github.com/repos/resenhadev123321/bugbrief/releases/latest").openConnection();
                connection.setInstanceFollowRedirects(false);
                connection.setConnectTimeout(4000);
                connection.setReadTimeout(5000);
                connection.setRequestProperty("Accept", "application/vnd.github+json");
                connection.setRequestProperty("User-Agent", "BugBriefAndroid/" + installedVersion());
                if (connection.getResponseCode() == 200) {
                    try (InputStream in = connection.getInputStream();
                         ByteArrayOutputStream out = new ByteArrayOutputStream()) {
                        byte[] buf = new byte[8192];
                        int n;
                        while ((n = in.read(buf)) != -1) {
                            if (out.size() + n > 512 * 1024) throw new java.io.IOException("Release too large");
                            out.write(buf, 0, n);
                        }
                        result = new JSONObject(new String(out.toByteArray(), StandardCharsets.UTF_8)).toString();
                    }
                }
            } catch (Exception ignored) {
                // Unavailable network or rate limit: report an error, never a stale update.
            } finally {
                if (connection != null) connection.disconnect();
                synchronized (updateLock) {
                    updateResponse = result;
                    updateLastCheck = System.currentTimeMillis();
                    updateInProgress = false;
                }
                deliverUpdateRelease(result);
            }
        }, "bugbrief-update-check").start();
    }

    private boolean isOfflineOnly() {
        SharedPreferences prefs = getSharedPreferences(PREFS, MODE_PRIVATE);
        return prefs.getBoolean(KEY_OFFLINE_ONLY, false);
    }

    private void loadInitialPage() {
        if (isOfflineOnly() || getServerUrl().isEmpty()) {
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
            hint.setText("Use HTTPS. Para testes em rede local confiável, digite http:// e o IP privado. HTTP não protege os dados em trânsito.");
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
                        if (!url.contains("://")) url = "https://" + url;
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

}
