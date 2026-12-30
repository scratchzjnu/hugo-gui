use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReferenceEntry {
    pub category: String,
    pub name: String,
    pub summary: String,
}

fn e(cat: &str, items: &[(&str, &str)]) -> Vec<ReferenceEntry> {
    items.iter().map(|(n, s)| ReferenceEntry { category: cat.to_string(), name: n.to_string(), summary: s.to_string() }).collect()
}

/// 195 built-in Hugo reference entries across 12 categories.
pub fn entries() -> Vec<ReferenceEntry> {
    let mut v = Vec::new();
    v.extend(e("Functions", &[
        ("absURL", "Returns an absolute URL based on the baseURL."),
        ("relURL", "Returns a relative URL taking the site's subpath into account."),
        ("anchorize", "Generates an HTML anchor based on input."),
        ("countwords", "Counts the words in a string."),
        ("countrunes", "Counts the runes (characters) in a string."),
        ("dateFormat", "Formats a date according to the given layout."),
        ("dict", "Creates a map from key-value pairs."),
        ("default", "Returns a default value if the value is unset."),
        ("delimit", "Loops through values and concatenates them with a delimiter."),
        ("echoParam", "Prints a parameter if set."),
        ("emojify", "Runs a string through the emoji emoticons processor."),
        ("eq", "Compares two values for equality."),
        ("errorf", "Logs an ERROR from a template."),
        ("findRE", "Returns a list of strings that match a regular expression."),
        ("first", "Slices an array to only the first N elements."),
        ("getenv", "Retrieves an environment variable."),
        ("highlight", "Highlights code with a syntax highlighter."),
        ("htmlEscape", "Escapes special characters for HTML."),
        ("humanize", "Returns the humanized version of an argument."),
        ("i18n", "Provides internationalization of strings."),
        ("imageConfig", "Returns image configuration for a given image."),
        ("in", "Checks if an element is in a set."),
        ("int", "Converts a value to an integer."),
        ("intersect", "Returns common elements of two arrays."),
        ("isset", "Returns true if the key is set in the given map."),
        ("jsonify", "Encodes a value as JSON."),
        ("lower", "Converts a string to lowercase."),
        ("markdownify", "Renders Markdown to HTML."),
        ("merge", "Deep merges two maps."),
        ("now", "Returns the current date and time."),
        ("partialCached", "Executes a partial template with caching."),
        ("printf", "Formats a string using the fmt package."),
        ("querify", "Builds a query string from a map."),
        ("ref", "Returns the permalink of a page by logical path."),
        ("relref", "Returns a relative permalink of a page."),
        ("replace", "Replaces occurrences of a string."),
        ("replaceRE", "Replaces occurrences matching a regular expression."),
        ("seq", "Creates a sequence of numbers."),
        ("shuffle", "Returns a shuffled copy of a list."),
        ("slice", "Creates a slice from arguments."),
        ("sort", "Sorts a list by a field."),
        ("split", "Splits a string by a delimiter."),
        ("strings.TrimSuffix", "Removes a suffix from a string."),
        ("substr", "Extracts a substring by position and length."),
        ("time", "Converts a value to a time.Time value."),
    ]));
    v.extend(e("Methods", &[
        (".RelPermalink", "The relative URL of the page, honoring baseURL subpaths."),
        (".Permalink", "The absolute URL of the page."),
        (".Title", "The page title from front matter or inferred."),
        (".Summary", "The page summary (manual or auto-truncated)."),
        (".Truncated", "Whether the summary was truncated."),
        (".Content", "The rendered page content."),
        (".Plain", "The page content stripped of HTML."),
        (".RawContent", "The raw Markdown content, including front matter if asked."),
        (".WordCount", "The number of words in the page content."),
        (".ReadingTime", "Estimated reading time in minutes."),
        (".FuzzyWordCount", "Word count rounded for display."),
        (".TableOfContents", "The table of contents for the page."),
        (".Render", "Renders a page with a specific layout or view."),
        (".RenderString", "Renders a Markdown string using the page's render hooks."),
        (".Scratch", "Page-level scratch space for storing values."),
        (".Store", "Page-level persistent key-value store."),
        (".Param", "Looks up a parameter from page or site front matter."),
        (".HasMenu", "Reports whether the page is in a menu."),
        (".IsMenuCurrent", "Reports whether the page is the current menu entry."),
        (".OutputFormats", "The output formats configured for the page."),
    ]));
    v.extend(e("Variables", &[
        (".Site", "The site object."),
        (".Page", "The current page in a template context."),
        (".Kind", "The page kind: home, page, section, taxonomy, term."),
        (".Type", "The content type of the page."),
        (".Section", "The top-level section of the page."),
        (".File", "File metadata: path, filename, extension, dir."),
        (".Date", "The page date."),
        (".Lastmod", "The last modification date."),
        (".PublishDate", "The publish date."),
        (".ExpiryDate", "The expiry date."),
        (".Draft", "Whether the page is a draft."),
        (".Params", "All page parameters from front matter."),
    ]));
    v.extend(e("Templates", &[
        ("baseof.html", "The base template; define blocks that child templates fill."),
        ("single.html", "Template for a single page."),
        ("list.html", "Template for a section, taxonomy or home list."),
        ("index.html", "Template for the home page / listing."),
        ("section.html", "Template for a section page."),
        ("taxonomy.html", "Template for a taxonomy list page."),
        ("term.html", "Template for a taxonomy term page."),
        ("404.html", "Template for the 404 page."),
        ("_markup/render-link.html", "Markdown render hook for links."),
        ("_markup/render-image.html", "Markdown render hook for images."),
        ("_markup/render-heading.html", "Markdown render hook for headings."),
        ("_markup/render-codeblock.html", "Markdown render hook for code blocks."),
        ("_default/baseof.html", "Default base template used across page kinds."),
        ("define", "Defines a named template block."),
        ("block", "Defines a block that can be overridden."),
        ("partial", "Includes a partial template."),
        ("partials/head.html", "Common partial for document head content."),
        ("shortcodes/", "Directory holding shortcode templates."),
    ]));
    v.extend(e("Partials", &[
        ("partials/header.html", "Site header partial."),
        ("partials/footer.html", "Site footer partial."),
        ("partials/head.html", "Document head partial."),
        ("partials/menu.html", "Navigation menu partial."),
        ("partials/pagination.html", "Pagination controls partial."),
        ("partials/terms.html", "Taxonomy terms partial."),
        ("partials/og-image.html", "Open Graph image partial."),
        ("partials/head/css.html", "Stylesheet includes partial."),
        ("partials/head/js.html", "Script includes partial."),
        ("partials/comments.html", "Comments integration partial."),
    ]));
    v.extend(e("Shortcodes", &[
        ("figure", "Inserts an image with caption and alt text."),
        ("gist", "Embeds a GitHub gist."),
        ("highlight", "Highlights code with a language."),
        ("instagram", "Embeds an Instagram post."),
        ("param", "Retrieves a parameter value."),
        ("ref", "Links to a page by logical path."),
        ("relref", "Links to a page with a relative URL."),
        ("twitter", "Embeds a tweet."),
        ("vimeo", "Embeds a Vimeo video."),
        ("youtube", "Embeds a YouTube video."),
    ]));
    v.extend(e("Front Matter", &[
        ("title", "The page title."),
        ("date", "The page date."),
        ("lastmod", "The last modification date."),
        ("draft", "Marks the page as a draft."),
        ("description", "A short description used in listings and SEO."),
        ("summary", "A manually specified summary."),
        ("tags", "List of tags."),
        ("categories", "List of categories."),
        ("keywords", "List of keywords."),
        ("slug", "Overrides the URL slug."),
        ("url", "Overrides the entire page path."),
        ("aliases", "Old URLs that redirect to this page."),
        ("weight", "Order of the page within its section."),
        ("publishDate", "The date the page becomes published."),
        ("expiryDate", "The date the page expires."),
        ("type", "The content type of the page."),
        ("layout", "Overrides the layout used to render the page."),
        ("outputs", "The output formats for this page."),
        ("menu", "Adds the page to one or more menus."),
        ("translationKey", "Links translations of the same page across languages."),
    ]));
    v.extend(e("Configuration", &[
        ("baseURL", "The site's public address."),
        ("title", "The site title."),
        ("theme", "The theme or themes to use."),
        ("languageCode", "The site's language code."),
        ("locale", "Locale setting used by Hugo 0.158 and later."),
        ("defaultContentLanguage", "The default content language."),
        ("buildDrafts", "Includes draft content in builds."),
        ("buildFuture", "Includes future-dated content in builds."),
        ("buildExpired", "Includes expired content in builds."),
        ("enableGitInfo", "Adds Git revision info to pages."),
        ("timeZone", "Sets the site's time zone."),
        ("params", "Custom site parameters."),
        ("markup", "Markdown rendering configuration."),
        ("markup.goldmark.renderer.unsafe", "Allows raw HTML in Markdown."),
        ("taxonomies", "Defines taxonomy types."),
        ("menus", "Defines site menus."),
        ("permalinks", "Configures URL patterns per section."),
        ("module", "Hugo Modules configuration."),
        ("ignoreLogs", "Silences specific warnings."),
        ("minify", "Minification settings."),
        ("uglyURLs", "Uses .html extensions instead of directories."),
        ("paginate", "Number of items per page in pagination."),
        ("outputs", "Output formats per page kind."),
        ("pagination", "Pagination configuration."),
        ("build", "Build options such as build.render."),
    ]));
    v.extend(e("Content", &[
        ("content/posts/hello.md", "A regular page stored as a single file."),
        ("content/posts/hello/index.md", "A leaf bundle with its own resources."),
        ("content/posts/_index.md", "A section landing page."),
        ("content/_index.md", "The home page content."),
        ("archetypes/default.md", "The default archetype for new content."),
        ("archetypes/post.md", "A custom archetype named post."),
        ("static/", "Files copied to the site root unchanged."),
        ("assets/", "Files processed by Hugo Pipes."),
        ("layouts/", "Project templates, taking precedence over themes."),
        ("themes/", "Installed themes."),
        ("data/", "Data files available to templates."),
        ("i18n/", "Translation files."),
        ("partials/", "Reusable template fragments."),
        ("shortcodes/", "Shortcode templates."),
        ("page bundle", "A directory grouping a page and its resources."),
    ]));
    v.extend(e("Build", &[
        ("hugo", "Builds the site into public/."),
        ("hugo server", "Starts the development server with LiveReload."),
        ("hugo new content", "Creates a new content page from an archetype."),
        ("hugo new site", "Scaffolds a new Hugo site."),
        ("hugo new theme", "Scaffolds a new Hugo theme."),
        ("hugo mod clean --all", "Clears the Hugo module cache."),
        ("--gc", "Runs garbage collection after the build."),
        ("--minify", "Minifies output."),
        ("--environment", "Selects the Hugo environment."),
        ("--showErrorLine", "Shows the exact error line in templates."),
    ]));
    v.extend(e("Performance", &[
        ("--disableFastRender", "Rebuilds the whole site on every change."),
        ("partialCached", "Caches partial output across pages."),
        ("resources.Get", "Fetches a resource from assets/."),
        ("resources.Fingerprint", "Fingerprints resources for cache busting."),
        ("Image processing", "Resizing, cropping and format conversion in templates."),
        ("Hugo Pipes", "Asset bundling, minification and transpilation."),
    ]));
    v.extend(e("CLI & Editors", &[
        ("hugo config", "Prints the effective site configuration."),
        ("hugo env", "Prints Hugo version and environment details."),
        ("hugo mod graph", "Prints the module dependency graph."),
        ("Hugo Documentation", "Official documentation at gohugo.io."),
    ]));
    v
}

pub fn search_entries(query: &str) -> Vec<ReferenceEntry> {
    let q = query.trim().to_lowercase();
    if q.is_empty() { return entries(); }
    entries()
        .into_iter()
        .filter(|e| e.name.to_lowercase().contains(&q) || e.summary.to_lowercase().contains(&q) || e.category.to_lowercase().contains(&q))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_195_entries_in_twelve_categories() {
        let all = entries();
        assert_eq!(all.len(), 195);
        let mut cats: Vec<String> = all.iter().map(|e| e.category.clone()).collect();
        cats.sort();
        cats.dedup();
        assert_eq!(cats.len(), 12);
    }

    #[test]
    fn search_matches_name_and_summary() {
        assert!(search_entries("relURL").iter().any(|e| e.name == "relURL"));
        assert!(search_entries("subpath").iter().any(|e| e.name == ".RelPermalink"));
    }
}
