// Shared, data-only translation. Never execute list directives, CSS or scriptlets.
use adblock::{
    lists::{FilterSet, ParseOptions, RuleTypes},
    Engine,
};

pub(super) fn options() -> ParseOptions {
    ParseOptions {
        rule_types: RuleTypes::NetworkOnly,
        ..Default::default()
    }
}

pub(super) fn engine(rules: String) -> Engine {
    let mut set = FilterSet::new(false);
    set.add_filter_list(rules, options());
    Engine::new_with_filter_set(set)
}

fn has_visual_rule(s: &str) -> bool {
    ["##", "#@#", "#?#", "#@?#", "#$#", "#@$#", "#%#", "#@%#"]
        .iter()
        .any(|x| s.contains(x))
}

pub(super) fn collect(s: &str, net: &mut String, pop: &mut String) {
    let mut conditional = 0_u32;
    for raw in s.lines() {
        let row = raw.trim();
        if row.starts_with("!#if ") {
            conditional += 1;
            continue;
        }
        if row == "!#endif" {
            conditional = conditional.saturating_sub(1);
            continue;
        }
        if conditional > 0
            || row.is_empty()
            || row.starts_with(['!', '[', '#'])
            || has_visual_rule(row)
        {
            continue;
        }
        let Some((pattern, tail)) = row.rsplit_once('$') else {
            net.push_str(row);
            net.push('\n');
            continue;
        };
        // A literal '$' at the end of a regexp is not an option separator.
        if row.starts_with('/') && row.ends_with('/') {
            net.push_str(row);
            net.push('\n');
            continue;
        }
        let options: Vec<_> = tail.split(',').collect();
        if options.iter().any(|s| {
            matches!(
                s.trim_start_matches('~').split('=').next().unwrap_or(""),
                "redirect"
                    | "redirect-rule"
                    | "rewrite"
                    | "replace"
                    | "removeparam"
                    | "queryprune"
                    | "urltransform"
                    | "urlskip"
                    | "csp"
                    | "permissions"
                    | "header"
                    | "removeheader"
                    | "cookie"
                    | "set-cookie"
                    | "generichide"
                    | "elemhide"
                    | "specifichide"
                    | "inline-script"
                    | "inline-font"
                    | "ghide"
                    | "shide"
                    | "ehide"
                    | "dnsrewrite"
            )
        }) {
            continue;
        }
        if options.contains(&"popup") {
            // Brave's RequestType has no popup. Use a dedicated engine: only
            // explicit popup rules get translated and queried as documents.
            // Keep domain/party/method and all exception constraints.
            let mut pop_opts = vec!["document"];
            let mut net_opts = Vec::new();
            let mut has_other_positive = false;
            for &opt in &options {
                if opt == "popup" {
                    continue;
                }
                let name = opt.trim_start_matches('~');
                if matches!(
                    name,
                    "script"
                        | "stylesheet"
                        | "image"
                        | "object"
                        | "xhr"
                        | "xmlhttprequest"
                        | "media"
                        | "font"
                        | "other"
                        | "ping"
                        | "websocket"
                        | "subdocument"
                        | "frame"
                        | "document"
                        | "doc"
                        | "object-subrequest"
                ) {
                    if !opt.starts_with('~') {
                        has_other_positive = true;
                    }
                } else {
                    pop_opts.push(opt);
                }
                net_opts.push(opt);
            }
            pop.push_str(&format!("{pattern}${}\n", pop_opts.join(",")));
            if has_other_positive {
                net.push_str(&format!("{pattern}${}\n", net_opts.join(",")));
            }
        } else if options.contains(&"~popup") {
            let rem: Vec<_> = options.into_iter().filter(|s| *s != "~popup").collect();
            net.push_str(pattern);
            if !rem.is_empty() {
                net.push('$');
                net.push_str(&rem.join(","));
            }
            net.push('\n');
        } else {
            net.push_str(row);
            net.push('\n');
        }
    }
}

pub(super) fn cosmetic_site_exceptions(text: &str, out: &mut String) {
    let mut conditional = 0u32;
    for line in text.lines().map(str::trim) {
        if line.starts_with("!#if ") {
            conditional += 1;
            continue;
        }
        if line == "!#endif" {
            conditional = conditional.saturating_sub(1);
            continue;
        }
        if conditional > 0 {
            continue;
        }
        let Some((pattern, opts)) = line.strip_prefix("@@").and_then(|s| s.rsplit_once('$')) else {
            continue;
        };
        if !opts.split(',').any(|opt| {
            matches!(
                opt,
                "document"
                    | "doc"
                    | "elemhide"
                    | "ehide"
                    | "generichide"
                    | "ghide"
                    | "specifichide"
                    | "shide"
            )
        }) {
            continue;
        }
        out.push_str(pattern);
        out.push_str("$document");
        for opt in opts.split(',') {
            if opt == "match-case"
                || opt.starts_with("domain=")
                || opt.starts_with("from=")
                || opt.starts_with("to=")
            {
                out.push(',');
                out.push_str(opt);
            }
        }
        out.push('\n');
    }
}
