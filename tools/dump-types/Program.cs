// Lists the types of a .NET assembly, and with a filter the fields and methods of the types whose
// name contains it. Reads metadata only, so it works on the interop assemblies BepInEx generates.
// Usage: dotnet run --project tools/dump-types -- <assembly.dll> [type name filter]
using System.Collections.Immutable;
using System.Reflection;
using System.Reflection.Metadata;
using System.Reflection.PortableExecutable;

if (args.Length < 1)
{
    Console.Error.WriteLine("Usage: dump-types <assembly.dll> [type name filter]");
    return 1;
}

var filter = args.Length > 1 ? args[1] : null;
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
        Console.WriteLine($"    field {stat}{Decode(() => field.DecodeSignature(names, null))} {md.GetString(field.Name)}");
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
    }
}
return 0;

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
