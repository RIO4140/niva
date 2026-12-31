package com.rio4140.niva;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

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

    static String updateDownloadUrl(String tag) {
        int[] version = parseVersion(tag);
        if (version == null) return null;
        return "https://niva-downloads.pages.dev/niva-terminal-"
                + version[0] + "." + version[1] + "." + version[2] + ".apk";
    }

    static final class ReleaseChoice {
        final String status;
        final String tag;
        final int[] version;
        final String fileName;
        final String url;
        final String checksum;
        final boolean asset;

        ReleaseChoice(String status, String tag, int[] version,
                String fileName, String url, String checksum, boolean asset) {
            this.status = status;
            this.tag = tag;
            this.version = version;
            this.fileName = fileName;
            this.url = url;
            this.checksum = checksum;
            this.asset = asset;
        }
    }


    static String certificateFailureReason(Set<String> installed,
            Set<String> archive, Set<String> expected) {
        if (certificateSetsMatch(installed, archive, expected)) return "";
        if (expected == null || expected.isEmpty()) {
            return "no_expected_certificate";
        }
        return "certificate_mismatch";
    }

    interface Clock {
        long nowMillis();
    }

    static String classifyInstallerStatus(int status) {
        switch (status) {
            case 0:
                return "success";
            case 2:
                return "policy_blocked";
            case 3:
                return "permission";
            case 5:
                return "signature_conflict";
            case 6:
                return "storage";
            case 7:
                return "incompatible";
            case 1:
            case 4:
            default:
                return "file";
        }
    }

    static String installerFailureMessage(String failureClass) {
        if ("policy_blocked".equals(failureClass)) {
            return "منع نظام الجهاز تثبيت التحديث";
        }
        if ("signature_conflict".equals(failureClass)) {
            return "توقيع ملف التحديث يتعارض مع التطبيق المثبت";
        }
        if ("incompatible".equals(failureClass)) {
            return "ملف التحديث غير متوافق مع هذا الجهاز";
        }
        if ("permission".equals(failureClass)) {
            return "أُلغي تثبيت التحديث قبل تأكيده";
        }
        if ("storage".equals(failureClass)) {
            return "لا توجد مساحة كافية لتثبيت التحديث";
        }
        if ("success".equals(failureClass)) {
            return "اكتمل تثبيت التحديث";
        }
        return "رفض المثبت ملف التحديث";
    }

    static final class EnvironmentFailureCounter {
        static final long WINDOW_MILLIS = 24L * 60L * 60L * 1000L;
        private Clock clock;
        private final java.util.List<String[]> entries =
                new java.util.ArrayList<>();
        private boolean policyBlocked;

        EnvironmentFailureCounter() {
            this(System::currentTimeMillis);
        }

        EnvironmentFailureCounter(Clock clock) {
            this.clock = clock == null
                    ? System::currentTimeMillis : clock;
        }

        synchronized int record(String nextReason) {
            if (nextReason == null) nextReason = "";
            prune(clock.nowMillis());
            if ("policy_blocked".equals(nextReason)) {
                policyBlocked = true;
                return 0;
            }
            entries.add(new String[] {nextReason,
                    Long.toString(clock.nowMillis())});
            return count();
        }

        synchronized void prune(long nowMillis) {
            entries.removeIf(entry -> {
                try {
                    return nowMillis - Long.parseLong(entry[1])
                            > WINDOW_MILLIS;
                } catch (NumberFormatException error) {
                    return true;
                }
            });
        }

        synchronized boolean shouldStop() {
            prune(clock.nowMillis());
            return policyBlocked || count() >= 3 || totalCount() >= 5;
        }

        synchronized boolean policyBlocked() {
            return policyBlocked;
        }

        synchronized String reason() {
            prune(clock.nowMillis());
            for (int i = entries.size() - 1; i >= 0; i--) {
                if (!entries.get(i)[0].isEmpty()) {
                    return entries.get(i)[0];
                }
            }
            return "";
        }

        synchronized List<String> reasons() {
            prune(clock.nowMillis());
            java.util.LinkedHashSet<String> out =
                    new java.util.LinkedHashSet<>();
            for (String[] entry : entries) {
                if (!entry[0].isEmpty()) out.add(entry[0]);
            }
            return new ArrayList<>(out);
        }

        private int countFor(String wanted) {
            int total = 0;
            for (String[] entry : entries) {
                if (entry[0].equals(wanted)) total++;
            }
            return total;
        }

        synchronized int count() {
            prune(clock.nowMillis());
            if (entries.isEmpty()) return 0;
            String current = entries.get(entries.size() - 1)[0];
            int total = 0;
            for (int i = entries.size() - 1; i >= 0; i--) {
                if (!entries.get(i)[0].equals(current)) break;
                total++;
            }
            return total;
        }

        synchronized int totalCount() {
            prune(clock.nowMillis());
            int total = 0;
            for (String[] entry : entries) {
                if (!entry[0].isEmpty()) total++;
            }
            return total;
        }

        synchronized java.util.Map<String, Integer> counts() {
            prune(clock.nowMillis());
            java.util.LinkedHashMap<String, Integer> out =
                    new java.util.LinkedHashMap<>();
            for (String[] entry : entries) {
                if (!entry[0].isEmpty()) {
                    out.merge(entry[0], 1, Integer::sum);
                }
            }
            return out;
        }

        synchronized void resolve(Set<String> resolved) {
            if (resolved == null || resolved.isEmpty()) return;
            for (String[] entry : entries) {
                if (resolved.contains(entry[0])) entry[0] = "";
            }
        }

        synchronized void reset() {
            entries.clear();
            policyBlocked = false;
        }

        synchronized String encode() {
            StringBuilder out = new StringBuilder();
            if (policyBlocked) out.append("policy_blocked\t0");
            for (String[] entry : entries) {
                if (out.length() > 0) out.append('\n');
                out.append(entry[0]).append('\t').append(entry[1]);
            }
            return out.toString();
        }

        synchronized void restore(String encoded, boolean dropOld) {
            entries.clear();
            policyBlocked = false;
            if (encoded == null || encoded.isEmpty()) return;
            for (String line : encoded.split("\n", -1)) {
                String[] parts = line.split("\t", -1);
                if (parts.length != 2) continue;
                long epoch;
                try {
                    epoch = Long.parseLong(parts[1]);
                } catch (NumberFormatException error) {
                    continue;
                }
                if ("policy_blocked".equals(parts[0])) {
                    policyBlocked = true;
                } else {
                    entries.add(new String[] {parts[0], parts[1]});
                }
            }
            if (dropOld) prune(clock.nowMillis());
        }
    }

    static EnvironmentFailureCounter decodeEnvironmentCounter(
            String encoded, Clock clock) {
        EnvironmentFailureCounter counter =
                new EnvironmentFailureCounter(clock);
        counter.restore(encoded, false);
        return counter;
    }

    static EnvironmentFailureCounter loadEnvironmentCounter(
            String encoded, Clock clock) {
        EnvironmentFailureCounter counter =
                new EnvironmentFailureCounter(clock);
        counter.restore(encoded, true);
        return counter;
    }

    static final class PersistedEnvironmentCounter {
        interface Store {
            String read();

            void write(String encoded);
        }

        private final Store store;
        private final EnvironmentFailureCounter counter =
                new EnvironmentFailureCounter();

        PersistedEnvironmentCounter(Store store) {
            this(store, System::currentTimeMillis);
        }

        PersistedEnvironmentCounter(Store store, Clock clock) {
            this.store = store;
            EnvironmentFailureCounter loaded = loadEnvironmentCounter(
                    store == null ? "" : store.read(), clock);
            counter.clock = clock == null
                    ? System::currentTimeMillis : clock;
            counter.restore(loaded.encode(), false);
        }

        synchronized int record(String reason) {
            int result = counter.record(reason);
            if (store != null) store.write(counter.encode());
            return result;
        }

        synchronized void resolve(Set<String> resolved) {
            counter.resolve(resolved);
            if (store != null) store.write(counter.encode());
        }

        synchronized void reset() {
            counter.reset();
            if (store != null) store.write(counter.encode());
        }

        synchronized boolean shouldStop() {
            return counter.shouldStop();
        }

        synchronized boolean policyBlocked() {
            return counter.policyBlocked();
        }

        synchronized int count() {
            return counter.count();
        }

        synchronized int totalCount() {
            return counter.totalCount();
        }

        synchronized java.util.Map<String, Integer> counts() {
            return counter.counts();
        }

        synchronized List<String> reasons() {
            return counter.reasons();
        }

        synchronized String encode() {
            return counter.encode();
        }
    }

    static final class FailedAttempt {
        final String version;
        final String checksum;
        final String failureClass;
        final String reason;

        FailedAttempt(String version, String checksum,
                String failureClass, String reason) {
            this.version = version;
            this.checksum = checksum == null ? ""
                    : checksum.toLowerCase(java.util.Locale.US);
            this.failureClass = failureClass;
            this.reason = reason == null ? "" : reason;
        }
    }

    static boolean isFileFailure(String failureClass) {
        return "file".equals(failureClass)
                || "signature_conflict".equals(failureClass)
                || "installer_unchanged".equals(failureClass);
    }

    static boolean isRecordedAttempt(String failureClass) {
        return isFileFailure(failureClass)
                || "incompatible".equals(failureClass)
                || "installer_aborted".equals(failureClass);
    }

    static String pendingInstallerOutcome(String targetVersion,
            long targetCode, String installedBefore, long beforeCode,
            String installedNow, long nowCode) {
        if (parseVersion(targetVersion) == null
                || parseVersion(installedBefore) == null
                || parseVersion(installedNow) == null) {
            return "none";
        }
        if (nowCode >= targetCode && nowCode > beforeCode) {
            return "installed";
        }
        if (nowCode == beforeCode) return "aborted";
        return "none";
    }

    static final class PendingInstallerMarker {
        final String targetVersion;
        final long targetCode;
        final String checksum;
        final String installedBefore;
        final long installedBeforeCode;
        final int sessionId;
        final long createdEpochMillis;

        PendingInstallerMarker(String targetVersion, long targetCode,
                String checksum, String installedBefore,
                long installedBeforeCode, int sessionId,
                long createdEpochMillis) {
            this.targetVersion = targetVersion;
            this.targetCode = targetCode;
            this.checksum = checksum == null ? ""
                    : checksum.toLowerCase(java.util.Locale.US);
            this.installedBefore = installedBefore;
            this.installedBeforeCode = installedBeforeCode;
            this.sessionId = sessionId;
            this.createdEpochMillis = createdEpochMillis;
        }
    }

    static String encodePendingInstallerMarker(
            PendingInstallerMarker marker) {
        if (marker == null) return "";
        return marker.targetVersion + ":" + marker.targetCode + "\t"
                + marker.checksum + "\t" + marker.installedBefore + ":"
                + marker.installedBeforeCode + "\t" + marker.sessionId
                + "\t" + marker.createdEpochMillis;
    }

    private static String[] decodeVersionCode(String value) {
        if (value == null) return null;
        int split = value.lastIndexOf(':');
        if (split <= 0 || split == value.length() - 1) return null;
        String version = value.substring(0, split);
        String code = value.substring(split + 1);
        if (parseVersion(version) == null) return null;
        try {
            if (Long.parseLong(code) < 0) return null;
        } catch (NumberFormatException error) {
            return null;
        }
        return new String[] {version, code};
    }

    static PendingInstallerMarker decodePendingInstallerMarker(
            String encoded) {
        if (encoded == null || encoded.isEmpty()) return null;
        String[] parts = encoded.split("\t", -1);
        if (parts.length != 5) return null;
        String[] target = decodeVersionCode(parts[0]);
        String[] before = decodeVersionCode(parts[2]);
        if (target == null || before == null
                || !parts[1].matches("[0-9a-fA-F]{64}")) {
            return null;
        }
        try {
            int sessionId = Integer.parseInt(parts[3]);
            long epoch = Long.parseLong(parts[4]);
            if (epoch <= 0) return null;
            return new PendingInstallerMarker(target[0],
                    Long.parseLong(target[1]), parts[1], before[0],
                    Long.parseLong(before[1]), sessionId, epoch);
        } catch (NumberFormatException error) {
            return null;
        }
    }

    static boolean isTerminalInstallerStatus(int status) {
        return status >= 0;
    }

    static String resolvePendingInstallerMarker(
            PendingInstallerMarker marker, String installedNow,
            long installedNowCode, String offeredChecksum,
            long nowMillis) {
        if (marker == null) return "none";
        if (nowMillis - marker.createdEpochMillis
                > 7L * 24L * 60L * 60L * 1000L) {
            return "drop";
        }
        String outcome = pendingInstallerOutcome(marker.targetVersion,
                marker.targetCode, marker.installedBefore,
                marker.installedBeforeCode, installedNow,
                installedNowCode);
        if ("installed".equals(outcome)) return "installed";
        if (!"aborted".equals(outcome)) return "drop";
        if (offeredChecksum == null || offeredChecksum.isEmpty()) {
            return "keep";
        }
        return marker.checksum.equals(
                offeredChecksum.toLowerCase(java.util.Locale.US))
                ? "record_aborted" : "drop";
    }

    static String environmentStopMessage(
            PersistedEnvironmentCounter counter) {
        if (counter.policyBlocked()) {
            return installerFailureMessage("policy_blocked");
        }
        return environmentStopMessage(counter.counter);
    }

    static String environmentStopMessage(
            EnvironmentFailureCounter counter) {
        if (counter.policyBlocked()) {
            return installerFailureMessage("policy_blocked");
        }
        java.util.List<String> parts = new ArrayList<>();
        for (java.util.Map.Entry<String, Integer> entry
                : counter.counts().entrySet()) {
            String label = "permission".equals(entry.getKey())
                    ? "صلاحية التثبيت غير مفعلة"
                    : "storage".equals(entry.getKey())
                            ? "المساحة غير كافية"
                            : "الاتصال غير متاح";
            parts.add(label + ": " + entry.getValue());
        }
        if (counter.totalCount() >= 5) {
            return "توقفت محاولات التحديث بعد " + counter.totalCount()
                    + " محاولات فاشلة في هذه الجلسة ("
                    + String.join(" + ", parts) + ")";
        }
        return "توقفت محاولات التحديث بعد " + counter.count()
                + " محاولات فاشلة للسبب نفسه، والمجموع "
                + counter.totalCount() + " (" + String.join(" + ", parts)
                + ")";
    }

    static List<FailedAttempt> recordFailedAttempt(
            List<FailedAttempt> attempts, FailedAttempt attempt) {
        List<FailedAttempt> out = new ArrayList<>();
        boolean blockedByFile = false;
        if (attempts != null) {
            for (FailedAttempt item : attempts) {
                if (item == null || !isRecordedAttempt(item.failureClass)) {
                    continue;
                }
                if (attempt != null
                        && "incompatible".equals(attempt.failureClass)
                        && "incompatible".equals(item.failureClass)) {
                    continue;
                }
                if (attempt == null
                        || !item.checksum.equals(attempt.checksum)) {
                    out.add(item);
                } else if (isFileFailure(item.failureClass)
                        && !isFileFailure(attempt.failureClass)) {
                    out.add(item);
                    blockedByFile = true;
                }
            }
        }
        if (!blockedByFile && attempt != null
                && isRecordedAttempt(attempt.failureClass)
                && attempt.checksum.matches("[0-9a-f]{64}")) {
            out.add(attempt);
        }
        return out;
    }

    static String failedAttemptDecision(ReleaseChoice choice,
            List<FailedAttempt> attempts) {
        if (choice == null || !"update".equals(choice.status)) return "none";
        Set<String> failedFiles = new HashSet<>();
        if (attempts != null) {
            for (FailedAttempt attempt : attempts) {
                if (attempt == null) continue;
                if ("incompatible".equals(attempt.failureClass)) {
                    String offered = choice.version == null ? choice.tag
                            : choice.version[0] + "." + choice.version[1]
                                    + "." + choice.version[2];
                    if (attempt.version.equals(offered)) {
                        return "blocked_incompatible:" + attempt.reason;
                    }
                    continue;
                }
                if (!isFileFailure(attempt.failureClass)) continue;
                failedFiles.add(attempt.checksum);
                if (attempt.checksum.equals(choice.checksum)) {
                    return "blocked_same:" + attempt.reason;
                }
            }
        }
        if (failedFiles.size() > 2) return "blocked_cap:" + failedFiles.size();
        return "offer";
    }

    static List<FailedAttempt> clearInstalledAttempts(
            List<FailedAttempt> attempts, String installedVersion) {
        List<FailedAttempt> out = new ArrayList<>();
        int[] installed = parseVersion(installedVersion);
        if (attempts == null) return out;
        for (FailedAttempt attempt : attempts) {
            int[] attempted = attempt == null ? null
                    : parseVersion(attempt.version);
            if (attempt != null && isRecordedAttempt(attempt.failureClass)
                    && (installed == null || attempted == null
                    || compareVersions(attempted, installed) > 0)) {
                out.add(attempt);
            }
        }
        return out;
    }

    static String encodeFailedAttempts(List<FailedAttempt> attempts) {
        StringBuilder out = new StringBuilder();
        if (attempts == null) return "";
        for (FailedAttempt attempt : attempts) {
            if (attempt == null || !isRecordedAttempt(attempt.failureClass)) {
                continue;
            }
            if (out.length() > 0) out.append('\n');
            out.append(attempt.version).append('\t')
                    .append(attempt.checksum).append('\t')
                    .append(attempt.failureClass).append('\t')
                    .append(attempt.reason.replace('\t', ' ')
                            .replace('\n', ' ').replace('\r', ' '));
        }
        return out.toString();
    }

    static List<FailedAttempt> decodeFailedAttempts(String encoded) {
        List<FailedAttempt> out = new ArrayList<>();
        if (encoded == null || encoded.isEmpty()) return out;
        for (String line : encoded.split("\n", -1)) {
            String[] parts = line.split("\t", 4);
            if (parts.length == 4 && parseVersion(parts[0]) != null
                    && parts[1].matches("[0-9a-fA-F]{64}")
                    && isRecordedAttempt(parts[2])) {
                out.add(new FailedAttempt(
                        parts[0], parts[1], parts[2], parts[3]));
            }
        }
        return out;
    }

    private static ReleaseChoice invalidRelease() {
        return new ReleaseChoice("invalid", null, null, null, null, null, false);
    }

    private static ReleaseChoice noRelease() {
        return new ReleaseChoice("none", null, null, null, null, null, false);
    }

    static boolean versionNameMatchesTag(String versionName, String tag) {
        int[] name = parseVersion(versionName);
        int[] tagged = parseVersion(tag);
        return name != null && tagged != null
                && name[0] == tagged[0] && name[1] == tagged[1]
                && name[2] == tagged[2];
    }

    static boolean certificateSetsMatch(Set<String> installed,
            Set<String> archive, Set<String> expected) {
        Set<String> installedSet = normalizeCertificates(installed);
        Set<String> archiveSet = normalizeCertificates(archive);
        if (installedSet == null || archiveSet == null
                || installedSet.isEmpty() || archiveSet.isEmpty()) {
            return false;
        }
        if (!installedSet.equals(archiveSet)) return false;
        if (expected == null || expected.isEmpty()) return true;
        Set<String> expectedSet = normalizeCertificates(expected);
        return expectedSet != null && !expectedSet.isEmpty()
                && expectedSet.equals(archiveSet);
    }

    private static Set<String> normalizeCertificates(Set<String> values) {
        if (values == null) return null;
        Set<String> out = new HashSet<>();
        for (String value : values) {
            if (value == null) return null;
            String normalized = value.replace(":", "").replace(" ", "")
                    .toLowerCase(java.util.Locale.US);
            if (!normalized.matches("[0-9a-f]{64}")) return null;
            out.add(normalized);
        }
        return out;
    }

    static ReleaseChoice selectRelease(String json, String localVersionName) {
        int[] local = parseVersion(localVersionName);
        if (json == null || local == null) return invalidRelease();
        Object parsed;
        try {
            JsonParser parser = new JsonParser(json);
            parsed = parser.parse();
            parser.requireEnd();
        } catch (RuntimeException e) {
            return invalidRelease();
        }
        List<Map<String, Object>> releases = new ArrayList<>();
        if (parsed instanceof Map) {
            @SuppressWarnings("unchecked")
            Map<String, Object> one = (Map<String, Object>) parsed;
            releases.add(one);
        } else if (parsed instanceof List) {
            for (Object item : (List<?>) parsed) {
                if (!(item instanceof Map)) return invalidRelease();
                @SuppressWarnings("unchecked")
                Map<String, Object> release = (Map<String, Object>) item;
                releases.add(release);
            }
        } else {
            return invalidRelease();
        }
        Map<String, Object> candidate = null;
        int[] candidateVersion = null;
        String candidateTag = null;
        Set<String> seenVersions = new HashSet<>();
        for (Map<String, Object> release : releases) {
            if (Boolean.TRUE.equals(release.get("draft"))
                    || Boolean.TRUE.equals(release.get("prerelease"))) {
                continue;
            }
            Object tagValue = release.get("tag_name");
            if (!(tagValue instanceof String)) return invalidRelease();
            String tag = (String) tagValue;
            int[] version = parseVersion(tag);
            if (version == null) return invalidRelease();
            String normalized = version[0] + "." + version[1] + "." + version[2];
            if (!seenVersions.add(normalized)) return invalidRelease();
            if (candidateVersion == null
                    || compareVersions(version, candidateVersion) > 0) {
                candidate = release;
                candidateVersion = version;
                candidateTag = tag;
            }
        }
        if (candidate == null) return noRelease();
        if (compareVersions(candidateVersion, local) <= 0) return noRelease();
        String fileName = "niva-terminal-" + candidateVersion[0] + "."
                + candidateVersion[1] + "." + candidateVersion[2] + ".apk";
        if (countChecksumTokens(candidate) != 1) return invalidRelease();
        Object assetsValue = candidate.get("assets");
        List<Map<String, Object>> assets = new ArrayList<>();
        if (assetsValue != null) {
            if (!(assetsValue instanceof List)) return invalidRelease();
            for (Object item : (List<?>) assetsValue) {
                if (!(item instanceof Map)) return invalidRelease();
                @SuppressWarnings("unchecked")
                Map<String, Object> asset = (Map<String, Object>) item;
                assets.add(asset);
            }
        }
        List<Map<String, Object>> apkAssets = new ArrayList<>();
        List<Map<String, Object>> exactAssets = new ArrayList<>();
        for (Map<String, Object> asset : assets) {
            Object nameValue = asset.get("name");
            if (!(nameValue instanceof String)) return invalidRelease();
            String name = (String) nameValue;
            if (name.toLowerCase(java.util.Locale.US).endsWith(".apk")) {
                apkAssets.add(asset);
                if (fileName.equals(name)) exactAssets.add(asset);
            }
        }
        if (!apkAssets.isEmpty()) {
            if (exactAssets.size() != 1) return invalidRelease();
            Map<String, Object> asset = exactAssets.get(0);
            Object urlValue = asset.get("browser_download_url");
            Object digestValue = asset.get("digest");
            if (!(urlValue instanceof String)
                    || !(digestValue instanceof String)) {
                return invalidRelease();
            }
            String url = (String) urlValue;
            if (!fileName.equals(urlLastSegment(url))) return invalidRelease();
            Matcher digest = Pattern.compile(
                    "sha256:([0-9a-fA-F]{64})").matcher((String) digestValue);
            if (!digest.matches()) return invalidRelease();
            return new ReleaseChoice("update", candidateTag, candidateVersion,
                    fileName, url,
                    digest.group(1).toLowerCase(java.util.Locale.US), true);
        }
        Object bodyValue = candidate.get("body");
        if (!(bodyValue instanceof String)) return invalidRelease();
        String body = (String) bodyValue;
        Matcher line = Pattern.compile(
                "(?m)^([0-9a-fA-F]{64})  ([^ \\r\\n]+)$").matcher(body);
        if (!line.find()) return invalidRelease();
        String checksum = line.group(1).toLowerCase(java.util.Locale.US);
        String namedFile = line.group(2);
        if (line.find() || !fileName.equals(namedFile)) {
            return invalidRelease();
        }
        String url = updateDownloadUrl(candidateTag);
        if (url == null || !fileName.equals(urlLastSegment(url))) {
            return invalidRelease();
        }
        return new ReleaseChoice("update", candidateTag, candidateVersion,
                fileName, url, checksum, false);
    }

    private static int compareVersions(int[] a, int[] b) {
        for (int i = 0; i < 3; i++) {
            if (a[i] != b[i]) return a[i] < b[i] ? -1 : 1;
        }
        return 0;
    }

    private static String urlLastSegment(String url) {
        if (url == null || url.contains("?") || url.contains("#")) return null;
        int slash = url.lastIndexOf('/');
        if (slash < 0 || slash == url.length() - 1) return null;
        return url.substring(slash + 1);
    }

    private static int countChecksumTokens(Object value) {
        if (value instanceof String) {
            Matcher matcher = Pattern.compile(
                    "(?<![0-9a-fA-F])[0-9a-fA-F]{64}(?![0-9a-fA-F])")
                    .matcher((String) value);
            int count = 0;
            while (matcher.find()) count++;
            return count;
        }
        if (value instanceof Map) {
            int count = 0;
            for (Object item : ((Map<?, ?>) value).values()) {
                count += countChecksumTokens(item);
            }
            return count;
        }
        if (value instanceof List) {
            int count = 0;
            for (Object item : (List<?>) value) {
                count += countChecksumTokens(item);
            }
            return count;
        }
        return 0;
    }

    private static final class JsonParser {
        private final String text;
        private int index;

        JsonParser(String text) {
            this.text = text;
        }

        Object parse() {
            Object value = value();
            skip();
            return value;
        }

        void requireEnd() {
            skip();
            if (index != text.length()) throw new IllegalArgumentException();
        }

        private void skip() {
            while (index < text.length()
                    && Character.isWhitespace(text.charAt(index))) {
                index++;
            }
        }

        private Object value() {
            skip();
            if (index >= text.length()) throw new IllegalArgumentException();
            char c = text.charAt(index);
            if (c == '{') return object();
            if (c == '[') return array();
            if (c == '"') return string();
            if (text.startsWith("true", index)) {
                index += 4;
                return Boolean.TRUE;
            }
            if (text.startsWith("false", index)) {
                index += 5;
                return Boolean.FALSE;
            }
            if (text.startsWith("null", index)) {
                index += 4;
                return null;
            }
            return number();
        }

        private Map<String, Object> object() {
            index++;
            Map<String, Object> out = new HashMap<>();
            skip();
            if (take('}')) return out;
            while (true) {
                skip();
                String key = string();
                skip();
                expect(':');
                out.put(key, value());
                skip();
                if (take('}')) return out;
                expect(',');
            }
        }

        private List<Object> array() {
            index++;
            List<Object> out = new ArrayList<>();
            skip();
            if (take(']')) return out;
            while (true) {
                out.add(value());
                skip();
                if (take(']')) return out;
                expect(',');
            }
        }

        private String string() {
            expect('"');
            StringBuilder out = new StringBuilder();
            while (index < text.length()) {
                char c = text.charAt(index++);
                if (c == '"') return out.toString();
                if (c != '\\') {
                    out.append(c);
                    continue;
                }
                if (index >= text.length()) throw new IllegalArgumentException();
                char escaped = text.charAt(index++);
                if (escaped == '"' || escaped == '\\' || escaped == '/') {
                    out.append(escaped);
                } else if (escaped == 'b') {
                    out.append('\b');
                } else if (escaped == 'f') {
                    out.append('\f');
                } else if (escaped == 'n') {
                    out.append('\n');
                } else if (escaped == 'r') {
                    out.append('\r');
                } else if (escaped == 't') {
                    out.append('\t');
                } else if (escaped == 'u') {
                    if (index + 4 > text.length()) {
                        throw new IllegalArgumentException();
                    }
                    out.append((char) Integer.parseInt(
                            text.substring(index, index + 4), 16));
                    index += 4;
                } else {
                    throw new IllegalArgumentException();
                }
            }
            throw new IllegalArgumentException();
        }

        private Double number() {
            int start = index;
            while (index < text.length()
                    && "-+0123456789.eE".indexOf(text.charAt(index)) >= 0) {
                index++;
            }
            if (start == index) throw new IllegalArgumentException();
            return Double.valueOf(text.substring(start, index));
        }

        private boolean take(char expected) {
            if (index < text.length() && text.charAt(index) == expected) {
                index++;
                return true;
            }
            return false;
        }

        private void expect(char expected) {
            if (!take(expected)) throw new IllegalArgumentException();
        }
    }

}
