package dev.rustfabric.worldedit.replay;

import com.google.common.base.CharMatcher;
import com.sk89q.util.StringUtil;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Random;

public final class StringChecks {
    private enum Item { STOVE, STONE, STONY, OAK_LOG }

    private StringChecks() {}

    private static void names() {
        var entries = new LinkedHashMap<String, Item>();
        entries.put("stove", Item.STOVE);
        entries.put("stony", Item.STONY);
        entries.put("oaklog", Item.OAK_LOG);
        assert StringUtil.lookup(entries, " Oak_LOG", false) == Item.OAK_LOG;
        assert StringUtil.lookup(entries, "stone", false) == null;
        assert StringUtil.lookup(entries, "stone", true) == Item.STOVE;
        assert StringUtil.lookup(entries, "xaklog", true) == null;
        assert StringUtil.lookup(entries, "saklog", true) == null;
        assert StringUtil.lookup(entries, "oaklong", true) == Item.OAK_LOG;
        entries.put("stone", Item.STONE);
        assert StringUtil.lookup(entries, "stone", true) == Item.STONE;
        System.out.println("RF_RESULT exact, fuzzy, tie and prefix");
    }

    private static void joins() {
        var words = new String[] {"first", "second", "third"};
        System.out.println("RF_RESULT words " + StringUtil.joinString(words, "-"));
        System.out.println("RF_RESULT numbers " + StringUtil.joinString(new int[] {1, 2, 3}, "/", 1));
        System.out.println("RF_RESULT objects " + StringUtil.joinString((Object[]) words, " | ", 1));
        System.out.println("RF_RESULT lists " + StringUtil.joinString(List.of(words), ",", 1));
        System.out.println("RF_RESULT quoted " + StringUtil.joinQuotedString(words, ",", 1, "'"));
        assert StringUtil.trimLength("𐐀abc", 3).equals("𐐀a");
        assert StringUtil.convertGlobToRegex("foo*?").matcher("food").matches();
    }

    private static void bracketSpans() {
        var visited = new StringBuilder();
        CharMatcher delimiter = new CharMatcher() {
            @Override public boolean matches(char c) {
                visited.append(c);
                return c == ',' || c == '|';
            }
        };
        String input = "ab[foo,'a,b']|c[{}],🪓,x{a,'b'";
        var parts = StringUtil.splitOutsideBrackets(input, delimiter);
        assert visited.toString().equals("ab|c,🪓,x") : visited;
        assert parts.equals(List.of("ab[foo,'a,b']", "c[{}]", "🪓", "x{a,'b'")) : parts;
        try {
            parts.add("mutated");
            throw new AssertionError("Expected immutable list");
        } catch (UnsupportedOperationException expected) {
            System.out.println("RF_RESULT predicate " + visited);
        }
        var random = new Random(732L);
        String alphabet = "λ,|[]{}\\\"'\uD800\uDC00\uDFFF";
        int result = 1;
        for (int t = 0; t < 256; t++) {
            var data = new StringBuilder();
            for (int i = 0; i < 67; i++) data.append(alphabet.charAt(random.nextInt(alphabet.length())));
            String text = data.toString();
            var split = StringUtil.splitOutsideBrackets(text, CharMatcher.anyOf(",|"));
            int position = StringUtil.findMatchingCloseBracket(text, t % text.length());
            result = 31 * result + position;
            result = 31 * result + split.hashCode();
            result = 31 * result + StringUtil.getLevenshteinDistance(text, text.substring(7, 56));
        }
        assert StringUtil.getLevenshteinDistance("a🪓", "a") == 2;
        System.out.println("RF_RESULT generated UTF-16 cases " + result);
    }

    public static void main(String[] args) {
        joins();
        names();
        bracketSpans();
    }
}
