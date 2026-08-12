package main

import (
	"bytes"
	"context"
	"fmt"
	"io"
	"log"
	"net"
	"net/http"
	"net/http/httputil"
	"net/url"
	"os"
	"strconv"
	"strings"
	"time"
)

const gatewayPrefix = "/app/com-tencent-tgpa-turborxnas"

const platformShim = `<script>
(() => {
  const source = "trimjs-extension-host";
  const platformConfig = {
    systemVersion: "1.2.0302",
    theme: "light",
    language: "zh-CN",
    systemLanguage: "zh-CN",
    format: { date: "YYYY-MM-DD", time: "24h" }
  };

  window.addEventListener("message", event => {
    const message = event.data;
    if (!message || message.source !== source || message.version !== 1 || message.kind !== "request") return;

    let result;
    switch (message.payload && message.payload.method) {
      case "handshake":
        result = { available: true };
        break;
      case "getPlatformConfig":
        result = platformConfig;
        break;
      default:
        result = null;
    }

    window.postMessage({
      source,
      version: 1,
      kind: "response",
      requestId: message.requestId,
      payload: { ok: true, result }
    }, "*");
  });
})();
</script>`

func main() {
	socket := envOrDefault("TGPA_GATEWAY_SOCKET", "/run/tgpa/tgpa-gateway.sock")
	listen := envOrDefault("TGPA_GATEWAY_LISTEN", "0.0.0.0")
	port := envOrDefault("TGPA_GATEWAY_PORT", "18080")

	target, err := url.Parse("http://tgpa-gateway")
	if err != nil {
		log.Fatal(err)
	}

	proxy := httputil.NewSingleHostReverseProxy(target)
	director := proxy.Director
	proxy.Director = func(request *http.Request) {
		director(request)
		// fnOS adds this after authenticating the user. The bundled gateway
		// rejects both static files and API requests when it is absent.
		request.Header.Set("X-Trim-Isadmin", "true")
		request.Header.Set("Accept-Encoding", "identity")
	}
	proxy.Transport = &http.Transport{
		DialContext: func(ctx context.Context, _, _ string) (net.Conn, error) {
			return (&net.Dialer{}).DialContext(ctx, "unix", socket)
		},
	}
	proxy.ModifyResponse = injectPlatformShim

	handler := http.HandlerFunc(func(response http.ResponseWriter, request *http.Request) {
		switch request.URL.Path {
		case "/":
			http.Redirect(response, request, gatewayPrefix+"/", http.StatusTemporaryRedirect)
		case gatewayPrefix:
			http.Redirect(response, request, gatewayPrefix+"/", http.StatusTemporaryRedirect)
		default:
			proxy.ServeHTTP(response, request)
		}
	})

	server := &http.Server{
		Addr:              net.JoinHostPort(listen, port),
		Handler:           handler,
		ReadHeaderTimeout: 10 * time.Second,
		IdleTimeout:       60 * time.Second,
	}
	log.Printf("WebUI listening on http://%s%s/", server.Addr, gatewayPrefix)
	log.Fatal(server.ListenAndServe())
}

func injectPlatformShim(response *http.Response) error {
	if response.Request.Method == http.MethodHead || !strings.HasPrefix(response.Header.Get("Content-Type"), "text/html") {
		return nil
	}

	body, err := io.ReadAll(response.Body)
	if err != nil {
		return err
	}
	if err := response.Body.Close(); err != nil {
		return err
	}

	modified := bytes.Replace(body, []byte("</head>"), []byte(platformShim+"</head>"), 1)
	if bytes.Equal(modified, body) {
		return fmt.Errorf("WebUI document has no closing head tag")
	}

	response.Body = io.NopCloser(bytes.NewReader(modified))
	response.ContentLength = int64(len(modified))
	response.Header.Set("Content-Length", strconv.Itoa(len(modified)))
	return nil
}

func envOrDefault(name, fallback string) string {
	if value := os.Getenv(name); value != "" {
		return value
	}
	return fallback
}
