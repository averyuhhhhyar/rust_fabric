package dev.rustfabric.worldedit;

import com.google.gson.GsonBuilder;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.command.util.PermissionCondition;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Comparator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.enginehub.piston.Command;
import org.enginehub.piston.part.ArgAcceptingCommandPart;
import org.enginehub.piston.part.CommandArgument;
import org.enginehub.piston.part.CommandFlag;
import org.enginehub.piston.part.CommandPart;
import org.enginehub.piston.part.SubCommandPart;

/** Observe Piston after all aliases, platform commands and permission conditions have been installed. */
public final class StockCatalog {
    private StockCatalog() {}

    public static void write() throws IOException {
        var manager = WorldEdit.getInstance().getPlatformManager().getPlatformCommandManager().getCommandManager();
        var entries = manager.getAllCommands().sorted(Comparator.comparing(Command::getName))
            .map(StockCatalog::command).toList();
        var gson = new GsonBuilder().disableHtmlEscaping().setPrettyPrinting().create();
        Files.writeString(Path.of("catalog.json"), gson.toJson(entries) + "\n");
    }

    private static Map<String, Object> command(Command command) {
        Map<String, Object> data = new LinkedHashMap<>();
        data.put("name", command.getName());
        data.put("aliases", List.copyOf(command.getAliases()));
        data.put("permissions", command.getCondition().as(PermissionCondition.class)
            .map(PermissionCondition::getPermissions).orElse(Set.of()).stream().sorted().toList());
        data.put("parts", command.getParts().stream().map(StockCatalog::part).toList());
        return data;
    }

    private static Map<String, Object> part(CommandPart part) {
        Map<String, Object> data = new LinkedHashMap<>();
        data.put("required", part.isRequired());
        if (part instanceof SubCommandPart sub) {
            data.put("commands", sub.getCommands().stream().sorted(Comparator.comparing(Command::getName))
                .map(StockCatalog::command).toList());
        }
        if (part instanceof CommandFlag flag) data.put("flag", flag.getName());
        if (part instanceof ArgAcceptingCommandPart arg) {
            data.put("argument", arg.getArgumentName().key());
            data.put("defaults", List.copyOf(arg.getDefaults()));
            data.put("types", arg.getTypes().stream().map(Object::toString).sorted().toList());
        }
        if (part instanceof CommandArgument arg) data.put("variable", arg.isVariable());
        return data;
    }
}
