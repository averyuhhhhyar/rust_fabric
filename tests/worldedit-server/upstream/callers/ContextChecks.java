package dev.rustfabric.worldedit.replay;

import com.sk89q.minecraft.util.commands.CommandContext;
import com.sk89q.minecraft.util.commands.CommandException;
import com.sk89q.minecraft.util.commands.CommandLocals;
import com.sk89q.minecraft.util.commands.SuggestionContext;
import com.sk89q.worldedit.internal.util.LogManagerCompat;
import java.util.AbstractSet;
import java.util.Arrays;
import java.util.Iterator;
import java.util.List;
import java.util.Random;
import java.util.Set;

@SuppressWarnings("deprecation")
public final class ContextChecks {
    private ContextChecks() {}

    private static final class Probe extends CommandContext {
        Probe(String[] raw, CommandLocals state) throws CommandException {
            super(raw, Set.of('n'), false, state, false);
        }

        void verify(String[] raw) {
            assert originalArgs == raw;
            assert parsedArgs.equals(List.of("a b", "-n", "3", "4.5"));
            assert originalArgIndices.equals(List.of(1, 2, 4, 5)) : originalArgIndices;
            assert parsedArgs.getFirst() == raw[1];
            assert getJoinedStrings(1).equals("''  -n 3 4.5");
            assert suggestionContext == SuggestionContext.hangingValue();
            raw[1] = "changed";
            assert getJoinedStrings(0).startsWith("changed ");
            assert getString(0).equals("a b");
            assert getString(2, 3).equals("3 4.5");
            assert getInteger(2) == 3 && getDouble(3) == 4.5;
            assert getInteger(4, 8) == 8 && getDouble(4, 9.5) == 9.5;
            assert Arrays.equals(getPaddedSlice(5, 1), new String[]{null, "3", "4.5"});
            assert Arrays.equals(getParsedPaddedSlice(2, 1), new String[]{null, "3", "4.5"});
            assert getFlags() == booleanFlags && getValueFlags() == valueFlags;
            getFlags().add('z');
            getValueFlags().put('n', "23");
            assert hasFlag('z') && getFlagInteger('n') == 23;
            System.out.println("RF_RESULT aliased " + getRemainingString(0));
        }
    }

    private static void sharedState() throws CommandException {
        var state = new CommandLocals();
        var raw = new String[]{"r", "a b", "''", "", "-n", "3", "4.5"};
        Probe parsed = new Probe(raw, state);
        assert parsed.matches("R") && parsed.getLocals() == state;
        assert state.put(String.class, "before") == null;
        assert state.put(String.class, "after").equals("before");
        assert state.containsKey(String.class) && state.containsValue("after");
        assert parsed.getLocals().get(String.class).equals("after");
        parsed.verify(raw);
    }

    private static void flags() throws CommandException {
        var calls = new StringBuilder();
        var flags = new AbstractSet<Character>() {
            @Override public int size() { throw new AssertionError(); }
            @Override public Iterator<Character> iterator() { throw new AssertionError(); }
            @Override public boolean contains(Object key) {
                calls.append(key);
                return key.equals('n') || key.equals('o');
            }
        };
        var field = new CommandContext("r -- -?x -n 1 -o", flags, true);
        assert field.getSuggestionContext().forFlag();
        assert field.getSuggestionContext().getFlag() == 'o';
        assert field.getString(0).equals("--");
        assert field.getFlagDouble('n') == 1;
        assert calls.toString().equals("?xno") : calls;
        System.out.println("RF_RESULT callbacks " + calls);
    }

    private static void errors() throws CommandException {
        assert new CommandContext("r \"a b -f -2 -- ''").hasFlag('f');
        for (String input : List.of("r \"a  b\"", "r 'abc ", "r \"a b -f  -2 -- ''", "r -n", "r -n 1 -n 2")) {
            try {
                new CommandContext(input, Set.of('n'));
                throw new AssertionError(input);
            } catch (StringIndexOutOfBoundsException | CommandException failure) {
                System.out.println("RF_RESULT " + failure);
            }
        }
        var error = new CommandException("bad flag");
        error.prependStack("sphere");
        error.prependStack("br");
        assert error.getCommandUsed("/", "2").equals("/br sphere 2");
    }

    private static void generated() {
        var random = new Random(814L);
        String[] tokens = {"", "'", "\"", "''", "'a", "b'", "-f", "-n", "--", "-1",
            "-?n", "x", "x\ty", "a b", "\uDFFF", "🪓", "λ", "9.5", "-n\n"};
        int hash = 1;
        for (int i = 0; i < 512; i++) {
            String[] raw = new String[1 + random.nextInt(20)];
            Arrays.setAll(raw, j -> tokens[random.nextInt(tokens.length)]);
            try {
                var parsed = new CommandContext(raw, Set.of('n'), i % 2 == 0, null, i % 3 != 0);
                hash = 31 * hash + Arrays.hashCode(parsed.getParsedSlice(0));
                hash = 31 * hash + parsed.getSuggestionContext().toString().hashCode();
                hash = 31 * hash + parsed.getFlags().hashCode();
                hash = 31 * hash + parsed.getValueFlags().hashCode();
                for (int j = 0; j < parsed.argsLength(); j++) {
                    hash = 31 * hash + parsed.getJoinedStrings(j).hashCode();
                }
            } catch (StringIndexOutOfBoundsException | CommandException failure) {
                hash = 31 * hash + failure.toString().hashCode();
            }
        }
        System.out.println("RF_RESULT generated " + hash);
    }

    private static void malformedArrays() throws CommandException {
        String[][] inputs = {
            {"r", null}, {"r", "'a", null}, {"r", "'a", "", null}, {null, "test"},
            {}, {"r", "''", "x", null}, {"r", "'a", "b'", null}
        };
        for (int index = 0; index < inputs.length; index++) {
            try {
                var command = new CommandContext(inputs[index]);
                assert index == 3 && command.getCommand() == null && command.argsLength() == 1;
                System.out.println("RF_RESULT null command");
            } catch (NullPointerException error) {
                assert index == 0 || index == 1 || index == 5 || index == 6;
                // JVM diagnostics can name compiler-generated slots under
                // -g:none. Compare the actual operation independently of names.
                String method = index == 1 ? "String.length()" : "String.isEmpty()";
                if (error.getMessage() != null) assert error.getMessage().contains(method) : error;
                System.out.println("RF_RESULT null field " + method);
            } catch (StringIndexOutOfBoundsException error) {
                assert index == 2;
                System.out.println("RF_RESULT " + error);
            } catch (ArrayIndexOutOfBoundsException error) {
                assert index == 4;
                System.out.println("RF_RESULT " + error);
            }
        }
    }

    private static final class LoggerOwner {
        static String name() {
            return LogManagerCompat.getLogger().getName();
        }
    }

    public static void main(String[] args) throws CommandException {
        sharedState();
        flags();
        errors();
        generated();
        malformedArrays();
        assert LogManagerCompat.getLogger().getName().equals(ContextChecks.class.getName());
        assert LoggerOwner.name().equals(LoggerOwner.class.getName());
        System.out.println("RF_RESULT logger " + LoggerOwner.name());
    }
}
