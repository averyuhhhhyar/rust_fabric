
// Initializing only the bridge runs the FFM handshake without starting a game.
final class Verify {
    public static void main(String[] args) throws Exception {
        for (String name : args) {
            Class.forName(name);
            System.out.println("Loaded " + name + " and checked its native ABI");
        }
    }
}
