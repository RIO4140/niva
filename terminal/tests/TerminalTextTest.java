package com.rio4140.niva;

public final class TerminalTextTest {
    private static int passed;

    private static void check(boolean value, String name) {
        if (!value) throw new AssertionError(name);
        passed++;
    }

    public static void main(String[] args) {
        check(TerminalText.isInputPrompt("~ $ "), "shell");
        check(TerminalText.isInputPrompt("~/work $ "), "dir");
        check(TerminalText.isInputPrompt("> "), "continuation");
        check(TerminalText.isConfirmationPrompt(
                "[٥/١١] التأكيد: هل تريد الاستمرار؟ [ن/ل] "), "install");
        check(TerminalText.isConfirmationPrompt(
                "هل تريد الاستمرار؟ [ن/ل] "), "reprompt");
        check(TerminalText.isInputPrompt(
                "[5/11] التأكيد: هل تريد الاستمرار؟ [ن/ل]"), "no-space");
        check(TerminalText.isConfirmationPrompt(
                "هل تريد الاستمرار؟ [نعم/لا] "), "legacy");
        check(!TerminalText.isInputPrompt(
                "[٤/١١] الخطة والحجم: جارٍ… تم"), "stage");
        check(TerminalText.isConfirmationPrompt(
                "هل تريد الاستمرار؟ [نعم/لا] "), "legacy");
        check(!TerminalText.isInputPrompt("الحالة: جلب الحزم ٥٠٪"), "progress");
        check(!TerminalText.isConfirmationPrompt("اكتب نعم"), "plain");
        check(TerminalText.isConfirmationPrompt(
                "هل تريد الاستمرار؟ [نعم/لا] "), "legacy");
        check(!TerminalText.isInputPrompt(null), "null");
        try {
            java.nio.file.Path main = java.nio.file.Path.of(
                    "terminal/src/com/rio4140/niva/MainActivity.java");
            String source = java.nio.file.Files.readString(main);
            int start = source.indexOf("private void appendOutput");
            int end = source.indexOf("private static String dirFromPrompt", start);
            String body = source.substring(start, end);
            check(!body.contains("isConfirmationPrompt"), "signal-only-confirmation");
            check(!body.contains("awaitingConfirmation ="), "signal-only-state");
            check(!body.contains("isInputPrompt"), "signal-only-input");
            check(body.contains("inputSignalOpen"), "signal-gated");
            check(source.contains("onPromptSignal(s)"), "prompt-signal");
        } catch (java.io.IOException e) {
            throw new AssertionError(e);
        }
        check(TerminalText.isAtBottom(1000, 1000, 40), "bottom-exact");
        check(TerminalText.isAtBottom(970, 1000, 40), "bottom-line-tolerance");
        check(!TerminalText.isAtBottom(900, 1000, 40), "scrolled-up");
        check(TerminalText.shouldPauseAutoScroll(40f), "drag-up-pauses");
        check(!TerminalText.shouldPauseAutoScroll(10f), "small-drag");
        check(!TerminalText.shouldPauseAutoScroll(-40f), "drag-down");
        check(TerminalText.countLines("a\nb\nc\n") == 3, "count-lines");
        check(TerminalText.countLines("") == 0, "count-empty");
        check("https://niva-downloads.pages.dev/niva-terminal-1.2.28.apk"
                .equals(TerminalText.updateDownloadUrl("1.2.28")), "fallback-url");
        check("https://niva-downloads.pages.dev/niva-terminal-1.2.30.apk"
                .equals(TerminalText.updateDownloadUrl("v1.2.30")), "fallback-url-v");
        check(TerminalText.updateDownloadUrl("1.2") == null, "fallback-url-bad");
        check(TerminalText.updateDownloadUrl("1.2.28/../x") == null, "fallback-url-path");
        String sum = "c96289c90f218ce44303dc4d8a30dc3299ea1f74297461fd8b812370c440a4d1";
        check(sum.equals(TerminalText.releaseChecksum(
                "{\"body\":\"SHA-256: " + sum + "\"}")), "checksum-labeled");
        check(sum.equals(TerminalText.releaseChecksum(
                "{\"digest\":\"sha256:" + sum + "\"}")), "checksum-digest");
        check(TerminalText.releaseChecksum("{\"body\":\"none\"}") == null,
                "checksum-missing");
        System.out.println(passed + "/" + passed);
    }
}
