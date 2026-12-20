// Lists the types of a .NET assembly, and with a filter the fields and methods of the types whose
// name contains it. Reads metadata only, so it works on the interop assemblies BepInEx generates.
// With --il, also lists the IL of each method (or of those whose name contains the method filter),
// with the called methods, fields and strings resolved: Mono games keep their IL, the interop
// assemblies have none.
// Usage: dotnet run --project tools/dump-types -- <assembly.dll> [type name filter] [--il [method filter]]
using System.Collections.Immutable;
using System.Reflection;
using System.Reflection.Metadata;
using System.Reflection.Metadata.Ecma335;
using System.Reflection.PortableExecutable;

System.Globalization.CultureInfo.CurrentCulture = System.Globalization.CultureInfo.InvariantCulture;

if (args.Length < 1)
{
    Console.Error.WriteLine("Usage: dump-types <assembly.dll> [type name filter]");
    return 1;
}

var filter = args.Length > 1 ? args[1] : null;
var ilAt = Array.IndexOf(args, "--il");
var il = ilAt > 1;
var methodFilter = il && args.Length > ilAt + 1 ? args[ilAt + 1] : null;
using var stream = File.OpenRead(args[0]);
using var pe = new PEReader(stream);
var md = pe.GetMetadataReader();
var names = new TypeNames();

foreach (var handle in md.TypeDefinitions)
{
    var type = md.GetTypeDefinition(handle);
    var name = TypeNames.FullName(md, handle);
    if (filter == null)
    {
        Console.WriteLine(name);
        continue;
    }
    if (!name.Contains(filter, StringComparison.OrdinalIgnoreCase)) continue;

    Console.WriteLine(name);
    foreach (var fh in type.GetFields())
    {
        var field = md.GetFieldDefinition(fh);
        var stat = (field.Attributes & FieldAttributes.Static) != 0 ? "static " : "";
        var constant = field.GetDefaultValue().IsNil ? "" : " = " + Constant(md, md.GetConstant(field.GetDefaultValue()));
        Console.WriteLine($"    field {stat}{Decode(() => field.DecodeSignature(names, null))} {md.GetString(field.Name)}{constant}");
    }
    foreach (var mh in type.GetMethods())
    {
        var method = md.GetMethodDefinition(mh);
        var stat = (method.Attributes & MethodAttributes.Static) != 0 ? "static " : "";
        var access = (method.Attributes & MethodAttributes.MemberAccessMask) == MethodAttributes.Public ? "public " : "private ";
        string signature;
        try
        {
            var sig = method.DecodeSignature(names, null);
            var paramNames = method.GetParameters()
                .Select(p => md.GetParameter(p))
                .Where(p => p.SequenceNumber > 0)
                .OrderBy(p => p.SequenceNumber)
                .Select(p => md.GetString(p.Name))
                .ToArray();
            var parameters = sig.ParameterTypes.Select((t, i) => i < paramNames.Length ? $"{t} {paramNames[i]}" : t);
            signature = $"{sig.ReturnType} {md.GetString(method.Name)}({string.Join(", ", parameters)})";
        }
        catch (BadImageFormatException)
        {
            signature = $"<undecodable> {md.GetString(method.Name)}";
        }
        Console.WriteLine($"    {access}{stat}{signature}");
        if (il && method.RelativeVirtualAddress != 0
            && (methodFilter == null || md.GetString(method.Name).Contains(methodFilter, StringComparison.OrdinalIgnoreCase)))
        {
            Il.Print(md, pe.GetMethodBody(method.RelativeVirtualAddress), names);
        }
    }
}
return 0;

// A literal field's value, as the compiler wrote it into the metadata
static string Constant(MetadataReader md, System.Reflection.Metadata.Constant constant)
{
    var blob = md.GetBlobReader(constant.Value);
    return constant.TypeCode switch
    {
        ConstantTypeCode.String => "\"" + blob.ReadUTF16(blob.Length) + "\"",
        ConstantTypeCode.Boolean => blob.ReadBoolean().ToString(),
        ConstantTypeCode.Char => blob.ReadChar().ToString(),
        ConstantTypeCode.SByte => blob.ReadSByte().ToString(),
        ConstantTypeCode.Byte => blob.ReadByte().ToString(),
        ConstantTypeCode.Int16 => blob.ReadInt16().ToString(),
        ConstantTypeCode.UInt16 => blob.ReadUInt16().ToString(),
        ConstantTypeCode.Int32 => blob.ReadInt32().ToString(),
        ConstantTypeCode.UInt32 => blob.ReadUInt32().ToString(),
        ConstantTypeCode.Int64 => blob.ReadInt64().ToString(),
        ConstantTypeCode.UInt64 => blob.ReadUInt64().ToString(),
        ConstantTypeCode.Single => blob.ReadSingle().ToString("R"),
        ConstantTypeCode.Double => blob.ReadDouble().ToString("R"),
        _ => "null",
    };
}

static string Decode(Func<string> decode)
{
    try { return decode(); }
    catch (BadImageFormatException) { return "<undecodable>"; }
}

sealed class TypeNames : ISignatureTypeProvider<string, object?>
{
    public static string FullName(MetadataReader md, TypeDefinitionHandle handle)
    {
        var type = md.GetTypeDefinition(handle);
        var name = md.GetString(type.Name);
        var outer = type.GetDeclaringType();
        if (!outer.IsNil) return FullName(md, outer) + "/" + name;
        var ns = md.GetString(type.Namespace);
        return ns.Length > 0 ? ns + "." + name : name;
    }

    public string GetArrayType(string elementType, ArrayShape shape) => elementType + "[]";
    public string GetByReferenceType(string elementType) => "ref " + elementType;
    public string GetFunctionPointerType(MethodSignature<string> signature) => "fnptr";
    public string GetGenericInstantiation(string genericType, ImmutableArray<string> typeArguments) =>
        genericType + "<" + string.Join(", ", typeArguments) + ">";
    public string GetGenericMethodParameter(object? genericContext, int index) => "!!" + index;
    public string GetGenericTypeParameter(object? genericContext, int index) => "!" + index;
    public string GetModifiedType(string modifier, string unmodifiedType, bool isRequired) => unmodifiedType;
    public string GetPinnedType(string elementType) => elementType;
    public string GetPointerType(string elementType) => elementType + "*";
    public string GetPrimitiveType(PrimitiveTypeCode typeCode) => typeCode.ToString();
    public string GetSZArrayType(string elementType) => elementType + "[]";
    public string GetTypeFromDefinition(MetadataReader md, TypeDefinitionHandle handle, byte rawTypeKind) =>
        FullName(md, handle);
    public string GetTypeFromReference(MetadataReader md, TypeReferenceHandle handle, byte rawTypeKind)
    {
        var type = md.GetTypeReference(handle);
        var ns = md.GetString(type.Namespace);
        var name = md.GetString(type.Name);
        return ns.Length > 0 ? ns + "." + name : name;
    }
    public string GetTypeFromSpecification(MetadataReader md, object? genericContext, TypeSpecificationHandle handle, byte rawTypeKind) =>
        md.GetTypeSpecification(handle).DecodeSignature(this, genericContext);
}

static class Il
{
    static readonly Dictionary<short, System.Reflection.Emit.OpCode> Codes = typeof(System.Reflection.Emit.OpCodes)
        .GetFields(BindingFlags.Public | BindingFlags.Static)
        .Select(f => (System.Reflection.Emit.OpCode)f.GetValue(null)!)
        .ToDictionary(o => o.Value);

    public static void Print(MetadataReader md, MethodBodyBlock body, TypeNames names)
    {
        var r = body.GetILReader();
        while (r.RemainingBytes > 0)
        {
            var at = r.Offset;
            short value = r.ReadByte();
            if (value == 0xFE) value = unchecked((short)(0xFE00 | r.ReadByte()));
            if (!Codes.TryGetValue(value, out var op))
            {
                Console.WriteLine($"        IL_{at:X4}: <unknown 0x{value:X}>");
                return;
            }
            var operand = op.OperandType switch
            {
                System.Reflection.Emit.OperandType.InlineNone => "",
                System.Reflection.Emit.OperandType.ShortInlineBrTarget => $"IL_{r.ReadSByte() + r.Offset:X4}",
                System.Reflection.Emit.OperandType.InlineBrTarget => $"IL_{r.ReadInt32() + r.Offset:X4}",
                System.Reflection.Emit.OperandType.ShortInlineI => r.ReadSByte().ToString(),
                System.Reflection.Emit.OperandType.ShortInlineVar => r.ReadByte().ToString(),
                System.Reflection.Emit.OperandType.InlineVar => r.ReadUInt16().ToString(),
                System.Reflection.Emit.OperandType.InlineI => r.ReadInt32().ToString(),
                System.Reflection.Emit.OperandType.InlineI8 => r.ReadInt64().ToString(),
                System.Reflection.Emit.OperandType.ShortInlineR => r.ReadSingle().ToString("R"),
                System.Reflection.Emit.OperandType.InlineR => r.ReadDouble().ToString("R"),
                System.Reflection.Emit.OperandType.InlineString =>
                    "\"" + md.GetUserString(MetadataTokens.UserStringHandle(r.ReadInt32() & 0xFFFFFF)) + "\"",
                System.Reflection.Emit.OperandType.InlineSwitch => Switch(ref r),
                _ => Token(md, MetadataTokens.EntityHandle(r.ReadInt32()), names),
            };
            Console.WriteLine($"        IL_{at:X4}: {op.Name} {operand}");
        }
    }

    static string Switch(ref BlobReader r)
    {
        var count = r.ReadInt32();
        var targets = new int[count];
        for (var i = 0; i < count; i++) targets[i] = r.ReadInt32();
        var end = r.Offset;
        return string.Join(", ", targets.Select(t => $"IL_{t + end:X4}"));
    }

    static string Token(MetadataReader md, EntityHandle handle, TypeNames names)
    {
        try
        {
            switch (handle.Kind)
            {
                case HandleKind.MethodDefinition:
                {
                    var m = md.GetMethodDefinition((MethodDefinitionHandle)handle);
                    return TypeNames.FullName(md, m.GetDeclaringType()) + "::" + md.GetString(m.Name);
                }
                case HandleKind.FieldDefinition:
                {
                    var f = md.GetFieldDefinition((FieldDefinitionHandle)handle);
                    return TypeNames.FullName(md, f.GetDeclaringType()) + "::" + md.GetString(f.Name);
                }
                case HandleKind.MemberReference:
                {
                    var m = md.GetMemberReference((MemberReferenceHandle)handle);
                    return Parent(md, m.Parent, names) + "::" + md.GetString(m.Name);
                }
                case HandleKind.MethodSpecification:
                {
                    var s = md.GetMethodSpecification((MethodSpecificationHandle)handle);
                    var args = s.DecodeSignature(names, null);
                    return Token(md, s.Method, names) + "<" + string.Join(", ", args) + ">";
                }
                case HandleKind.TypeDefinition:
                case HandleKind.TypeReference:
                case HandleKind.TypeSpecification:
                    return Parent(md, handle, names);
                default:
                    return handle.Kind.ToString();
            }
        }
        catch (BadImageFormatException)
        {
            return "<undecodable>";
        }
    }

    static string Parent(MetadataReader md, EntityHandle handle, TypeNames names) => handle.Kind switch
    {
        HandleKind.TypeDefinition => TypeNames.FullName(md, (TypeDefinitionHandle)handle),
        HandleKind.TypeReference => names.GetTypeFromReference(md, (TypeReferenceHandle)handle, 0),
        HandleKind.TypeSpecification => names.GetTypeFromSpecification(md, null, (TypeSpecificationHandle)handle, 0),
        _ => handle.Kind.ToString(),
    };
}
