package probe;

import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.Linker;
import java.lang.foreign.SymbolLookup;
import java.lang.invoke.MethodHandle;

// The test inspects this class without loading a graphics device.
final class RendererProbe {
    static final String OLD_DEVICE = "old_device";
    static final String OLD_RENDER = "old";
    static final MethodHandle DEVICE = link("current_device", FunctionDescriptor.ofVoid());
    static final MethodHandle RENDER = link("current", FunctionDescriptor.ofVoid());

    @SuppressWarnings("restricted")
    private static MethodHandle link(String symbol, FunctionDescriptor descriptor) {
        return Linker.nativeLinker().downcallHandle(
            SymbolLookup.loaderLookup().findOrThrow(symbol), descriptor);
    }
}
