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
        String other = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        String fallback = "{\"tag_name\":\"1.2.30\",\"body\":\"" + sum
                + "  niva-terminal-1.2.30.apk\",\"assets\":[]}";
        TerminalText.ReleaseChoice choice =
                TerminalText.selectRelease(fallback, "1.2.28");
        check("update".equals(choice.status), "release-fallback-status");
        check(sum.equals(choice.checksum), "release-fallback-checksum");
        check("niva-terminal-1.2.30.apk".equals(choice.fileName),
                "release-fallback-name");
        check(choice.url.endsWith("/niva-terminal-1.2.30.apk"),
                "release-fallback-url");
        check(!choice.asset, "release-fallback-source");
        String asset = "{\"tag_name\":\"1.2.30\",\"body\":\"notes\","
                + "\"assets\":[{\"name\":\"niva-terminal-1.2.30.apk\","
                + "\"browser_download_url\":\"https://example.test/"
                + "niva-terminal-1.2.30.apk\",\"digest\":\"sha256:"
                + sum + "\"}]}";
        choice = TerminalText.selectRelease(asset, "1.2.28");
        check("update".equals(choice.status) && choice.asset,
                "release-asset-status");
        check(sum.equals(choice.checksum), "release-asset-checksum");
        check("invalid".equals(TerminalText.selectRelease(
                "{\"tag_name\":\"1.2.30\",\"body\":\"SHA-256: " + sum
                        + "\",\"assets\":[]}", "1.2.28").status),
                "checksum-free-text-rejected");
        check("invalid".equals(TerminalText.selectRelease(
                "{\"tag_name\":\"1.2.30\",\"body\":\"" + sum
                        + " niva-terminal-1.2.30.apk\",\"assets\":[]}",
                "1.2.28").status), "checksum-one-space-rejected");
        check("invalid".equals(TerminalText.selectRelease(
                "{\"tag_name\":\"1.2.30\",\"body\":\"" + sum
                        + "  niva-terminal-1.2.29.apk\",\"assets\":[]}",
                "1.2.28").status), "checksum-wrong-file-rejected");
        check("invalid".equals(TerminalText.selectRelease(
                "{\"tag_name\":\"1.2.30\",\"body\":\"" + sum
                        + "  niva-terminal-1.2.30.apk\\n" + other
                        + "  niva-terminal-1.2.30.apk\",\"assets\":[]}",
                "1.2.28").status), "checksum-multiple-rejected");
        check("invalid".equals(TerminalText.selectRelease(
                "{\"tag_name\":\"1.2.30\",\"body\":\"none\",\"assets\":[]}",
                "1.2.28").status), "checksum-missing-rejected");
        check("invalid".equals(TerminalText.selectRelease(
                "{\"tag_name\":\"1.2.30\",\"body\":\"" + sum
                        + "  niva-terminal-1.2.30.apk\",\"assets\":[{"
                        + "\"name\":\"niva-terminal-1.2.30.apk\","
                        + "\"browser_download_url\":\"https://example.test/"
                        + "niva-terminal-1.2.30.apk\",\"digest\":\"sha256:"
                        + other + "\"}]}", "1.2.28").status),
                "checksum-mixed-sources-rejected");
        check("invalid".equals(TerminalText.selectRelease(
                "{\"tag_name\":\"1.2.30\",\"body\":\"notes\",\"assets\":[{"
                        + "\"name\":\"niva-terminal-1.2.30.apk\","
                        + "\"browser_download_url\":\"https://example.test/"
                        + "other.apk\",\"digest\":\"sha256:" + sum + "\"}]}",
                "1.2.28").status), "asset-url-name-rejected");
        check("invalid".equals(TerminalText.selectRelease(
                "{\"tag_name\":\"1.2.30\",\"body\":\"notes\",\"assets\":[{"
                        + "\"name\":\"one.apk\",\"browser_download_url\":"
                        + "\"https://example.test/one.apk\",\"digest\":"
                        + "\"sha256:" + sum + "\"},{\"name\":\"two.apk\","
                        + "\"browser_download_url\":\"https://example.test/"
                        + "two.apk\"}]}", "1.2.28").status),
                "asset-multiple-unselected-rejected");
        String exactAmongMany = "{\"tag_name\":\"1.2.30\",\"body\":\"notes\","
                + "\"assets\":[{\"name\":\"other.apk\","
                + "\"browser_download_url\":\"https://example.test/other.apk\"},"
                + "{\"name\":\"niva-terminal-1.2.30.apk\","
                + "\"browser_download_url\":\"https://example.test/"
                + "niva-terminal-1.2.30.apk\",\"digest\":\"sha256:"
                + sum + "\"}]}";
        check("update".equals(TerminalText.selectRelease(
                exactAmongMany, "1.2.28").status),
                "asset-exact-selection");
        check("none".equals(TerminalText.selectRelease(
                fallback, "1.2.30").status), "release-equal-none");
        check("none".equals(TerminalText.selectRelease(
                fallback, "1.2.31").status), "release-older-none");
        check("invalid".equals(TerminalText.selectRelease(
                "[" + fallback + ",{\"tag_name\":\"v1.2.30\","
                        + "\"body\":\"x\",\"assets\":[]}]", "1.2.28").status),
                "release-duplicate-rejected");
        check("invalid".equals(TerminalText.selectRelease(
                "{\"tag_name\":\"1.2.30-rc1\",\"body\":\"x\",\"assets\":[]}",
                "1.2.28").status), "release-unparsable-rejected");
        check(TerminalText.versionNameMatchesTag("1.2.30", "v1.2.30"),
                "version-name-tag-match");
        check(!TerminalText.versionNameMatchesTag("1.2.28", "1.2.30"),
                "version-name-tag-loop-rejected");
        check(!TerminalText.versionNameMatchesTag("1.2.31", "1.2.30"),
                "version-name-tag-higher-rejected");
        java.util.Set<String> installed = java.util.Set.of(sum);
        java.util.Set<String> archive = java.util.Set.of(sum.toUpperCase());
        java.util.Set<String> different = java.util.Set.of(other);
        check(TerminalText.certificateSetsMatch(
                installed, archive, java.util.Set.of()),
                "certificate-same-absent-expected");
        check(TerminalText.certificateSetsMatch(
                installed, archive, installed),
                "certificate-expected-match");
        check(!TerminalText.certificateSetsMatch(
                installed, different, java.util.Set.of()),
                "certificate-different-rejected");
        check(!TerminalText.certificateSetsMatch(
                installed, archive, different),
                "certificate-expected-mismatch-rejected");
        check(!TerminalText.certificateSetsMatch(
                java.util.Set.of(), archive, java.util.Set.of()),
                "certificate-installed-unreadable-rejected");
        check(!TerminalText.certificateSetsMatch(
                installed, java.util.Set.of(), java.util.Set.of()),
                "certificate-unsigned-rejected");
        check(TerminalText.certificateSetsMatch(
                java.util.Set.of(sum, other), java.util.Set.of(other, sum),
                java.util.Set.of()), "certificate-multiple-exact-set");
        check(!TerminalText.certificateSetsMatch(
                installed, java.util.Set.of(sum, other), java.util.Set.of()),
                "certificate-multiple-extra-rejected");
        java.util.List<TerminalText.FailedAttempt> attempts =
                java.util.List.of();
        attempts = TerminalText.recordFailedAttempt(attempts,
                new TerminalText.FailedAttempt(
                        "1.2.30", sum, "file", "wrong-signature"));
        TerminalText.ReleaseChoice sameFile =
                TerminalText.selectRelease(fallback, "1.2.28");
        check(TerminalText.failedAttemptDecision(sameFile, attempts)
                .equals("blocked_same:wrong-signature"),
                "attempt-same-file-blocked");
        String corrected = "{\"tag_name\":\"1.2.30\",\"body\":\"" + other
                + "  niva-terminal-1.2.30.apk\",\"assets\":[]}";
        check(TerminalText.failedAttemptDecision(
                TerminalText.selectRelease(corrected, "1.2.28"), attempts)
                .equals("offer"), "attempt-corrected-file-offered");
        java.util.List<TerminalText.FailedAttempt> environment =
                TerminalText.recordFailedAttempt(java.util.List.of(),
                        new TerminalText.FailedAttempt(
                                "1.2.30", sum, "environment", "network"));
        check(environment.isEmpty(), "attempt-environment-not-recorded");
        check(TerminalText.failedAttemptDecision(sameFile, environment)
                .equals("offer"), "attempt-network-retry-offered");
        java.util.List<TerminalText.FailedAttempt> unchanged =
                TerminalText.recordFailedAttempt(java.util.List.of(),
                        new TerminalText.FailedAttempt("1.2.30", sum,
                                "installer_unchanged", "unchanged"));
        check(TerminalText.failedAttemptDecision(sameFile, unchanged)
                .startsWith("blocked_same:"), "attempt-installer-unchanged");
        java.util.List<TerminalText.FailedAttempt> capped = attempts;
        capped = TerminalText.recordFailedAttempt(capped,
                new TerminalText.FailedAttempt("1.2.31", other,
                        "file", "bad"));
        capped = TerminalText.recordFailedAttempt(capped,
                new TerminalText.FailedAttempt("1.2.32",
                        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                        "file", "bad"));
        String fourth = "{\"tag_name\":\"1.2.33\",\"body\":\""
                + "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
                + "  niva-terminal-1.2.33.apk\",\"assets\":[]}";
        check(TerminalText.failedAttemptDecision(
                TerminalText.selectRelease(fourth, "1.2.28"), capped)
                .equals("blocked_cap:3"), "attempt-cap-blocked");
        check(TerminalText.clearInstalledAttempts(attempts, "1.2.30")
                .isEmpty(), "attempt-cleared-on-installed");
        check(TerminalText.decodeFailedAttempts(
                TerminalText.encodeFailedAttempts(attempts)).size() == 1,
                "attempt-encode-roundtrip");
        check(TerminalText.certificateFailureReason(
                installed, different, java.util.Set.of())
                .equals("no_expected_certificate"),
                "certificate-no-expected-reason");
        check(TerminalText.certificateFailureReason(
                installed, archive, different)
                .equals("certificate_mismatch"),
                "certificate-mismatch-reason");
        TerminalText.EnvironmentFailureCounter counter =
                new TerminalText.EnvironmentFailureCounter();
        check(counter.record("permission") == 1, "environment-count-1");
        check(counter.record("permission") == 2, "environment-count-2");
        check(!counter.shouldStop(), "environment-not-stopped-2");
        check(counter.record("permission") == 3, "environment-count-3");
        check(counter.shouldStop(), "environment-stopped-3");
        check(counter.record("network") == 1, "environment-state-change");
        check(counter.totalCount() == 4, "environment-total-count");
        counter.reset();
        check(counter.count() == 0, "environment-reset");
        check(counter.totalCount() == 0, "environment-total-reset");
        check(counter.record("permission") == 1,
                "environment-alternating-1");
        check(counter.record("network") == 1,
                "environment-alternating-2");
        check(counter.record("permission") == 1,
                "environment-alternating-3");
        check(counter.record("network") == 1,
                "environment-alternating-4");
        check(!counter.shouldStop(), "environment-alternating-below-cap");
        check(counter.record("permission") == 1,
                "environment-alternating-5");
        check(counter.totalCount() == 5, "environment-alternating-total");
        check(counter.shouldStop(), "environment-alternating-stopped");
        check(counter.reasons().size() == 2,
                "environment-alternating-reasons");
        counter.resolve(java.util.Set.of("network"));
        check(counter.totalCount() == 3,
                "environment-resolve-network-total");
        check(counter.reasons().equals(java.util.List.of("permission")),
                "environment-resolve-network-reason");
        check(!counter.shouldStop(), "environment-resolve-network-open");
        counter.resolve(java.util.Set.of("permission"));
        check(counter.totalCount() == 0, "environment-resolve-all");
        check(TerminalText.pendingInstallerOutcome(
                "1.2.30", "1.2.28", "1.2.28").equals("aborted"),
                "installer-pending-aborted");
        check(TerminalText.pendingInstallerOutcome(
                "1.2.30", "1.2.28", "1.2.30").equals("installed"),
                "installer-pending-installed");
        check(TerminalText.pendingInstallerOutcome(
                "1.2.30", "1.2.28", "1.2.29").equals("none"),
                "installer-pending-other-version");
        java.util.List<TerminalText.FailedAttempt> aborted =
                TerminalText.recordFailedAttempt(java.util.List.of(),
                        new TerminalText.FailedAttempt("1.2.30", sum,
                                "installer_aborted", "aborted"));
        check(aborted.size() == 1, "installer-aborted-recorded");
        check(TerminalText.failedAttemptDecision(sameFile, aborted)
                .equals("offer"), "installer-aborted-retry-offered");
        check(TerminalText.decodeFailedAttempts(
                TerminalText.encodeFailedAttempts(aborted)).size() == 1,
                "installer-aborted-roundtrip");
        check(TerminalText.clearInstalledAttempts(aborted, "1.2.28")
                .size() == 1, "installer-aborted-kept-before-install");
        check(TerminalText.clearInstalledAttempts(aborted, "1.2.30")
                .isEmpty(), "installer-aborted-cleared-on-install");
        java.util.List<TerminalText.FailedAttempt> fileThenAborted =
                TerminalText.recordFailedAttempt(attempts,
                        new TerminalText.FailedAttempt("1.2.30", sum,
                                "installer_aborted", "aborted"));
        check(fileThenAborted.size() == 1
                && "file".equals(fileThenAborted.get(0).failureClass),
                "installer-aborted-keeps-file-failure");

        TerminalText.EnvironmentFailureCounter alternating =
                new TerminalText.EnvironmentFailureCounter();
        int firstStop = 0;
        for (int attempt = 1; attempt <= 30; attempt++) {
            alternating.record(attempt % 2 == 1 ? "permission" : "network");
            if (firstStop == 0 && alternating.shouldStop()) {
                firstStop = attempt;
            }
        }
        check(firstStop == 5, "barai-2.3-alternating-stops-at-fifth");
        check(firstStop < 6, "barai-2.6-thirty-attempts-stopped-before-six");
        TerminalText.EnvironmentFailureCounter messageCounter =
                new TerminalText.EnvironmentFailureCounter();
        messageCounter.record("permission");
        messageCounter.record("network");
        messageCounter.record("permission");
        messageCounter.record("network");
        messageCounter.record("permission");
        String stopMessage = TerminalText.environmentStopMessage(
                messageCounter);
        check(stopMessage.contains("5") && stopMessage.contains(": 3")
                && stopMessage.contains(": 2"),
                "barai-2.4-stop-message-total-and-breakdown");
        messageCounter.reset();
        check(messageCounter.record("permission") == 1
                && messageCounter.totalCount() == 1,
                "barai-2.5-reset-clears-both-counters");
        String otherSum = "b".repeat(64);
        TerminalText.PendingInstallerMarker marker =
                new TerminalText.PendingInstallerMarker(
                        "1.2.30", sum, "1.2.28", 41);
        String savedMarker = TerminalText.encodePendingInstallerMarker(marker);
        TerminalText.PendingInstallerMarker reopened =
                TerminalText.decodePendingInstallerMarker(savedMarker);
        check(reopened != null && reopened.sessionId == 41
                && reopened.checksum.equals(sum),
                "barai-1.1-marker-survives-process-death");
        int[] terminalStatuses = {0, 1, 2, 3, 4, 5, 6, 7};
        boolean allTerminal = true;
        for (int status : terminalStatuses) {
            allTerminal &= TerminalText.isTerminalInstallerStatus(status);
        }
        check(allTerminal && !TerminalText.isTerminalInstallerStatus(-1),
                "barai-1.2-terminal-broadcasts-clear-marker");
        check(TerminalText.resolvePendingInstallerMarker(
                reopened, "1.2.28", sum).equals("record_aborted"),
                "barai-1.3-unchanged-version-records-aborted-once");
        int noMarkerRecords = 0;
        for (int open = 0; open < 5; open++) {
            if (!TerminalText.resolvePendingInstallerMarker(
                    null, "1.2.28", sum).equals("none")) {
                noMarkerRecords++;
            }
        }
        check(noMarkerRecords == 0, "barai-1.4-no-marker-no-record-five-opens");
        check(TerminalText.resolvePendingInstallerMarker(
                reopened, "1.2.28", otherSum).equals("drop"),
                "barai-1.5-marker-checksum-mismatch-drops-without-record");
        System.out.println(passed + "/" + passed);
    }
}
