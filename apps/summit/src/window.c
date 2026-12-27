#include <webkit2/webkit2.h>
static gboolean restrict_navigation(WebKitWebView *view, WebKitPolicyDecision *decision,
                                    WebKitPolicyDecisionType type, gpointer root) {
    (void)view;
    if (type == WEBKIT_POLICY_DECISION_TYPE_RESPONSE) return FALSE;
    WebKitNavigationAction *nav = webkit_navigation_policy_decision_get_navigation_action(
        WEBKIT_NAVIGATION_POLICY_DECISION(decision));
    const char *url = webkit_uri_request_get_uri(webkit_navigation_action_get_request(nav));
    (void)view;
    if (type == WEBKIT_POLICY_DECISION_TYPE_NAVIGATION_ACTION && g_str_has_prefix(url, root))
        return FALSE;
    webkit_policy_decision_ignore(decision);
    return TRUE;
}
int summit_window(const char *url) {
    if (!gtk_init_check(NULL, NULL)) return 1;
    GtkWidget *window = gtk_window_new(GTK_WINDOW_TOPLEVEL);
    gtk_window_set_title(GTK_WINDOW(window), "Summit · Learning Centre");
    gtk_window_set_default_size(GTK_WINDOW(window), 1180, 760);
    GtkWidget *view = webkit_web_view_new();
    g_signal_connect(view, "decide-policy", G_CALLBACK(restrict_navigation), (gpointer)url);
    gtk_container_add(GTK_CONTAINER(window), view);
    g_signal_connect(window, "destroy", G_CALLBACK(gtk_main_quit), NULL);
    webkit_web_view_load_uri(WEBKIT_WEB_VIEW(view), url);
    gtk_widget_show_all(window);
    gtk_main();
    return 0;
}
