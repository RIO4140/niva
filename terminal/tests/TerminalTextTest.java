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
        System.out.println(passed + "/" + passed);
    }
}
