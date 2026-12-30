package com.rio4140.niva;

import java.util.ArrayList;
import java.util.List;

final class TerminalText {

    private TerminalText() {
    }

    static List<String> tokenize(String line) {
        List<String> tokens = new ArrayList<>();
        if (line == null) return tokens;
        StringBuilder current = new StringBuilder();
        boolean inToken = false;
        char quote = 0;
        for (int i = 0; i < line.length(); i++) {
            char c = line.charAt(i);
            if (quote != 0) {
                if (c == quote) {
                    quote = 0;
                } else if (c == '\\' && quote == '"'
                        && i + 1 < line.length()) {
                    current.append(line.charAt(++i));
                } else {
                    current.append(c);
                }
                inToken = true;
            } else if (c == '"' || c == '\'') {
                quote = c;
                inToken = true;
            } else if (c == '\\' && i + 1 < line.length()) {
                current.append(line.charAt(++i));
                inToken = true;
            } else if (Character.isWhitespace(c)) {
                if (inToken) {
                    tokens.add(current.toString());
                    current.setLength(0);
                    inToken = false;
                }
            } else {
                current.append(c);
                inToken = true;
            }
        }
        if (inToken) tokens.add(current.toString());
        return tokens;
    }

    static String firstToken(String line) {
        List<String> tokens = tokenize(line);
        return tokens.isEmpty() ? "" : tokens.get(0);
    }

    static String tokenAt(String line, int index) {
        List<String> tokens = tokenize(line);
        return index >= 0 && index < tokens.size() ? tokens.get(index) : null;
    }

    static String normalizeSmartQuotes(String line) {
        if (line == null) return "";
        StringBuilder out = new StringBuilder(line.length());
        for (int i = 0; i < line.length(); i++) {
            char c = line.charAt(i);
            if (c == '\u201C' || c == '\u201D') {
                out.append('"');
            } else if (c == '\u2018' || c == '\u2019') {
                out.append('\'');
            } else {
                out.append(c);
            }
        }
        return out.toString();
    }

    static int[] parseVersion(String tag) {
        if (tag == null) return null;
        String t = tag.trim();
        if (t.startsWith("v") || t.startsWith("V")) t = t.substring(1);
        String[] parts = t.split("\\.", -1);
        if (parts.length != 3) return null;
        int[] version = new int[3];
        for (int i = 0; i < 3; i++) {
            if (parts[i].isEmpty()) return null;
            for (int j = 0; j < parts[i].length(); j++) {
                if (!Character.isDigit(parts[i].charAt(j))) return null;
            }
            try {
                version[i] = Integer.parseInt(parts[i]);
            } catch (NumberFormatException e) {
                return null;
            }
        }
        return version;
    }

    static String sanitizeBasename(String name) {
        if (name == null) return "";
        String base = name.replace('\\', '/');
        int slash = base.lastIndexOf('/');
        if (slash >= 0) base = base.substring(slash + 1);
        return base.trim();
    }

    static String truncateName(String name, int maxLength) {
        if (name == null) return "";
        if (name.length() <= maxLength) return name;
        int dot = name.lastIndexOf('.');
        String ext = dot > 0 ? name.substring(dot) : "";
        if (ext.length() >= maxLength) {
            return name.substring(0, maxLength);
        }
        return name.substring(0, maxLength - ext.length()) + ext;
    }

    static boolean isShellPrompt(String tail) {
        if (tail == null) return false;
        if ("> ".equals(tail)) return true;
        if ("~ $ ".equals(tail)) return true;
        if (tail.startsWith("~/") && tail.endsWith(" $ ")) {
            String mid = tail.substring(2, tail.length() - 3);
            return !mid.trim().isEmpty() && !mid.contains("\n");
        }
        return false;
    }

    static boolean isConfirmationPrompt(String tail) {
        if (tail == null) return false;
        String trimmed = tail.trim();
        return (trimmed.endsWith("[ن/ل]") || trimmed.endsWith("[نعم/لا]"))
                && trimmed.contains("هل تريد الاستمرار؟");
    }

    static boolean isInputPrompt(String tail) {
        return isShellPrompt(tail) || isConfirmationPrompt(tail);
    }

    static boolean isValidDownloadFilename(String name) {
        if (name == null || name.isEmpty() || name.length() > 128) {
            return false;
        }
        if (".".equals(name) || "..".equals(name)) return false;
        for (int i = 0; i < name.length(); i++) {
            char c = name.charAt(i);
            if (c < 0x20 || c == 0x7F || "<>:\"/\\|?*".indexOf(c) >= 0) {
                return false;
            }
        }
        return true;
    }

    static boolean isAtBottom(int scrollY, int maxScroll, int lineHeight) {
        int tolerance = Math.max(4, lineHeight);
        return scrollY >= maxScroll - tolerance;
    }

    static boolean shouldPauseAutoScroll(float dragDy) {
        return dragDy > 24f;
    }

    static int countLines(String chunk) {
        if (chunk == null || chunk.isEmpty()) return 0;
        int lines = 0;
        for (int i = 0; i < chunk.length(); i++) {
            if (chunk.charAt(i) == '\n') lines++;
        }
        return Math.max(1, lines);
    }
}
