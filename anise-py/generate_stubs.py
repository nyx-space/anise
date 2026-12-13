from __future__ import annotations

import argparse
import ast
import datetime
import importlib
import inspect
import re
import subprocess
import sys
import types
import typing
from dataclasses import dataclass, field
from functools import reduce
from typing import Any, Dict, List, Mapping, Optional, Set, Tuple, Union


ANISE_MODULES = [
    "anise",
    "anise.astro",
    "anise.time",
    "anise.constants",
    "anise.utils",
    "anise.rotation",
    "anise.analysis",
    "anise.instrument",
]

BUILTIN_TYPES = {
    "int",
    "float",
    "str",
    "bool",
    "bytes",
    "bytearray",
    "complex",
    "None",
    "list",
    "tuple",
    "dict",
    "set",
    "frozenset",
    "object",
    "type",
}


def path_to_type(*elements: str) -> ast.expr:
    base: ast.expr = ast.Name(id=elements[0], ctx=ast.Load())
    for e in elements[1:]:
        base = ast.Attribute(value=base, attr=e, ctx=ast.Load())
    return base


OBJECT_MEMBERS = dict(inspect.getmembers(object))
EXCEPTION_MEMBERS = dict(inspect.getmembers(Exception))

# Only universal Python object-protocol dunders whose types are fixed by the Python data model.
# Arithmetic, iterator, container, and pickling dunders are intentionally omitted here so that
# missing type definitions raise an error instead of silently falling back to typing.Any.
BUILTINS: Dict[str, Union[None, Tuple[List[ast.expr], ast.expr]]] = {
    "__annotations__": None,
    "__bool__": ([], path_to_type("bool")),
    "__bytes__": ([], path_to_type("bytes")),
    "__class__": None,
    "__del__": None,
    "__delattr__": None,
    "__dict__": None,
    "__dir__": None,
    "__doc__": None,
    "__eq__": ([path_to_type("object")], path_to_type("bool")),
    "__format__": ([path_to_type("str")], path_to_type("str")),
    "__ge__": ([path_to_type("object")], path_to_type("bool")),
    "__getattribute__": None,
    "__gt__": ([path_to_type("object")], path_to_type("bool")),
    "__hash__": ([], path_to_type("int")),
    "__init_subclass__": None,
    "__int__": ([], path_to_type("int")),
    "__le__": ([path_to_type("object")], path_to_type("bool")),
    "__len__": ([], path_to_type("int")),
    "__lt__": ([path_to_type("object")], path_to_type("bool")),
    "__module__": None,
    "__ne__": ([path_to_type("object")], path_to_type("bool")),
    "__new__": None,
    "__reduce__": None,
    "__reduce_ex__": None,
    "__repr__": ([], path_to_type("str")),
    "__setattr__": None,
    "__sizeof__": None,
    "__str__": ([], path_to_type("str")),
    "__subclasshook__": None,
    "__weakref__": None,
}

# Explicit aliases for Rust/third-party names that appear in docstrings.
TYPE_ALIASES: Dict[str, str] = {
    "DafDataType": "anise.astro.DataType",
    "PyLocationDataSet": "anise.LocationDataSet",
    "PySpacecraftDataSet": "anise.astro.SpacecraftDataSet",
    "PyReportScalars": "anise.analysis.ReportScalars",
    "PyStateSpec": "anise.analysis.StateSpec",
    "PyEventArc": "anise.analysis.EventArc",
    "PyFrameSpec": "anise.analysis.FrameSpec",
    "PyOrthogonalFrame": "anise.analysis.OrthogonalFrame",
    "PyScalarExpr": "anise.analysis.ScalarExpr",
    "PyVectorExpr": "anise.analysis.VectorExpr",
    "PyDcmExpr": "anise.analysis.DcmExpr",
    "numpy.array": "numpy.ndarray",
    "numpy.ndarray": "numpy.ndarray",
    "np.ndarray": "numpy.ndarray",
    "np.array": "numpy.ndarray",
}


@dataclass(frozen=True)
class ExplicitSig:
    """Explicit signature definition for CPython C-slot methods (whose docstrings CPython
    overwrites), variadic overloaded constructors, and external crate (hifitime) methods
    without docstring annotations."""

    params: List[Tuple[str, str]]
    returns: str
    is_static: bool = False
    is_class: bool = False
    posonly: bool = False
    defaults: Dict[str, Any] = field(default_factory=dict)


# Keyed by fully-qualified element path: "module.Class.method".
# Multiple ExplicitSig entries produce @typing.overload declarations.
EXPLICIT_SIGNATURES: Dict[str, List[ExplicitSig]] = {
    # CPython C-slot methods in anise (CPython discards Rust docstrings on tp_iter / nb_multiply)
    "anise.rotation.DCM.__mul__": [
        ExplicitSig([("value", "DCM")], "DCM", posonly=True),
    ],
    "anise.rotation.DCM.__rmul__": [
        ExplicitSig([("value", "DCM")], "DCM", posonly=True),
    ],
    "anise.rotation.Quaternion.__mul__": [
        ExplicitSig([("value", "Quaternion")], "Quaternion", posonly=True),
    ],
    "anise.rotation.Quaternion.__rmul__": [
        ExplicitSig([("value", "Quaternion")], "Quaternion", posonly=True),
    ],
    "anise.astro.Ephemeris.__iter__": [
        ExplicitSig([], "typing.Iterator[EphemerisRecord]"),
    ],
    # Variadic *args constructor in anise.astro.Orbit (accepts either 6 floats + epoch + frame
    # or a 6-element numpy array + epoch + frame)
    "anise.astro.Orbit.__new__": [
        ExplicitSig(
            [
                ("x_km", "float"),
                ("y_km", "float"),
                ("z_km", "float"),
                ("vx_km_s", "float"),
                ("vy_km_s", "float"),
                ("vz_km_s", "float"),
                ("epoch", "Epoch"),
                ("frame", "Frame"),
            ],
            "Orbit",
            posonly=True,
        ),
        ExplicitSig(
            [
                ("pos_vel", "numpy.ndarray"),
                ("epoch", "Epoch"),
                ("frame", "Frame"),
            ],
            "Orbit",
            posonly=True,
        ),
    ],
    # External hifitime crate (anise.time) methods without :rtype: or on C-slots
    "anise.time.Duration.EPSILON": [
        ExplicitSig([], "Duration", is_class=True),
    ],
    "anise.time.Duration.MAX": [
        ExplicitSig([], "Duration", is_class=True),
    ],
    "anise.time.Duration.MIN": [
        ExplicitSig([], "Duration", is_class=True),
    ],
    "anise.time.Duration.MIN_NEGATIVE": [
        ExplicitSig([], "Duration", is_class=True),
    ],
    "anise.time.Duration.MIN_POSITIVE": [
        ExplicitSig([], "Duration", is_class=True),
    ],
    "anise.time.Duration.ZERO": [
        ExplicitSig([], "Duration", is_class=True),
    ],
    "anise.time.Duration.__add__": [
        ExplicitSig([("value", "Duration")], "Duration", posonly=True),
    ],
    "anise.time.Duration.__radd__": [
        ExplicitSig([("value", "Duration")], "Duration", posonly=True),
    ],
    "anise.time.Duration.__sub__": [
        ExplicitSig([("value", "Duration")], "Duration", posonly=True),
    ],
    "anise.time.Duration.__rsub__": [
        ExplicitSig([("value", "Duration")], "Duration", posonly=True),
    ],
    "anise.time.Duration.__mul__": [
        ExplicitSig([("value", "float")], "Duration", posonly=True),
    ],
    "anise.time.Duration.__rmul__": [
        ExplicitSig([("value", "float")], "Duration", posonly=True),
    ],
    "anise.time.Duration.__getnewargs__": [
        ExplicitSig([], "tuple[str]"),
    ],
    "anise.time.Epoch.__add__": [
        ExplicitSig([("value", "Duration")], "Epoch", posonly=True),
    ],
    "anise.time.Epoch.__radd__": [
        ExplicitSig([("value", "Duration")], "Epoch", posonly=True),
    ],
    "anise.time.Epoch.__sub__": [
        ExplicitSig([("value", "Duration")], "Epoch", posonly=True),
        ExplicitSig([("value", "Epoch")], "Duration", posonly=True),
    ],
    "anise.time.Epoch.__rsub__": [
        ExplicitSig([("value", "Epoch")], "Duration", posonly=True),
    ],
    "anise.time.Epoch.__getnewargs__": [
        ExplicitSig([], "tuple[str]"),
    ],
    "anise.time.TimeSeries.__iter__": [
        ExplicitSig([], "TimeSeries"),
    ],
    "anise.time.TimeSeries.__next__": [
        ExplicitSig([], "Epoch"),
    ],
    "anise.time.TimeSeries.__getnewargs__": [
        ExplicitSig([], "tuple[Epoch, Epoch, Duration, bool]"),
    ],
    "anise.time.Unit.from_seconds": [
        ExplicitSig([], "float"),
    ],
    "anise.time.Unit.in_seconds": [
        ExplicitSig([], "float"),
    ],
    "anise.time.Unit.__add__": [
        ExplicitSig([("value", "Unit")], "Duration", posonly=True),
    ],
    "anise.time.Unit.__radd__": [
        ExplicitSig([("value", "Unit")], "Duration", posonly=True),
    ],
    "anise.time.Unit.__sub__": [
        ExplicitSig([("value", "Unit")], "Duration", posonly=True),
    ],
    "anise.time.Unit.__rsub__": [
        ExplicitSig([("value", "Unit")], "Duration", posonly=True),
    ],
    "anise.time.Unit.__mul__": [
        ExplicitSig([("value", "float")], "Duration", posonly=True),
    ],
    "anise.time.Unit.__rmul__": [
        ExplicitSig([("value", "float")], "Duration", posonly=True),
    ],
}


_TYPE_REGISTRY: Optional[Tuple[Dict[str, str], Set[str]]] = None


def get_type_registry() -> Tuple[Dict[str, str], Set[str]]:
    """Introspect all anise modules to build:
    - type_mapping: short name / alias -> canonical dotted path (e.g. 'Frame' -> 'anise.astro.Frame')
    - known_anise_types: set of all valid canonical anise type paths (including nested variant classes)
    """
    global _TYPE_REGISTRY
    if _TYPE_REGISTRY is not None:
        return _TYPE_REGISTRY

    type_mapping: Dict[str, str] = {}
    known_anise_types: Set[str] = set()
    # Map (cls_obj) -> canonical "mod.ClassName"
    canonical_for_obj: Dict[type, str] = {}

    loaded_mods: List[Tuple[str, Any]] = []
    for mod_name in ANISE_MODULES:
        try:
            loaded_mods.append((mod_name, importlib.import_module(mod_name)))
        except ImportError:
            continue

    # First pass: prefer modules matching cls.__module__
    for mod_name, mod in loaded_mods:
        all_names = set(getattr(mod, "__all__", []))
        for name, val in inspect.getmembers(mod):
            if name.startswith("__"):
                continue
            if all_names and name not in all_names:
                continue
            if inspect.isclass(val):
                fqn = f"{mod_name}.{name}"
                if val not in canonical_for_obj or val.__module__ == mod_name:
                    canonical_for_obj[val] = fqn

    # Second pass: populate known types & short-name mapping
    for cls_obj, fqn in canonical_for_obj.items():
        known_anise_types.add(fqn)
        short_name = fqn.split(".")[-1]
        type_mapping[short_name] = fqn
        # Register nested classes (e.g. PyO3 complex enum variants)
        for nested_name, nested_val in inspect.getmembers(cls_obj):
            if not nested_name.startswith("_") and inspect.isclass(nested_val):
                nested_fqn = f"{fqn}.{nested_name}"
                known_anise_types.add(nested_fqn)
                type_mapping[f"{short_name}.{nested_name}"] = nested_fqn

    for alias, target in TYPE_ALIASES.items():
        type_mapping[alias] = target

    _TYPE_REGISTRY = (type_mapping, known_anise_types)
    return _TYPE_REGISTRY


def _canonical_reexport_source(
    member_name: str, member_value: type, current_module: str
) -> Optional[Tuple[str, str]]:
    """If `member_value` is a class defined in another `anise` module (e.g. `anise.PyReportScalars`
    re-exported from `anise.analysis.ReportScalars`, or `anise.instrument.Ellipsoid` re-exported
    from `anise.astro.Ellipsoid`), return `(source_module, source_class_name)`. Otherwise `None`."""
    owner_mod = member_value.__module__
    if owner_mod == current_module or not owner_mod.startswith("anise"):
        return None
    if owner_mod not in ANISE_MODULES:
        return None
    try:
        mod = importlib.import_module(owner_mod)
    except ImportError:
        return None
    if getattr(mod, member_value.__name__, None) is member_value:
        return (owner_mod, member_value.__name__)
    return None


def module_stubs(module: Any) -> ast.Module:
    types_to_import: Set[str] = set()
    reexported_submodules: Set[str] = set()
    reexported_classes: List[Tuple[str, str, str]] = []  # (src_mod, src_name, as_name)
    classes: List[ast.stmt] = []
    functions: List[ast.stmt] = []
    errors: List[str] = []

    all_names = set(getattr(module, "__all__", []))
    members = inspect.getmembers(module)

    for member_name, member_value in members:
        element_path = [module.__name__, member_name]
        if member_name.startswith("__"):
            continue
        if all_names and member_name not in all_names:
            continue

        if inspect.ismodule(member_value):
            reexported_submodules.add(member_name)
        elif inspect.isclass(member_value):
            reexport = _canonical_reexport_source(
                member_name, member_value, module.__name__
            )
            if reexport is not None:
                reexported_classes.append((reexport[0], reexport[1], member_name))
            else:
                classes.append(
                    class_stubs(
                        member_name,
                        member_value,
                        element_path,
                        types_to_import,
                        errors,
                    )
                )
        elif inspect.isbuiltin(member_value) or inspect.isroutine(member_value):
            functions.extend(
                function_stubs(
                    member_name,
                    member_value,
                    element_path,
                    types_to_import,
                    errors,
                    in_class=False,
                )
            )
        else:
            errors.append(
                f"Unsupported root construction '{member_name}' ({type(member_value).__name__}) in {module.__name__}"
            )

    if errors:
        error_list = "\n  - ".join(errors)
        raise ValueError(
            f"Failed to generate stubs for {module.__name__} ({len(errors)} error(s)):\n  - {error_list}"
        )

    # Add metadata constants if they exist in the module
    for meta in ["__author__", "__version__"]:
        if hasattr(module, meta):
            functions.append(
                ast.AnnAssign(
                    target=ast.Name(id=meta, ctx=ast.Store()),
                    annotation=ast.Name(id="str", ctx=ast.Load()),
                    value=ast.Constant(getattr(module, meta)),
                    simple=1,
                )
            )

    # Resolve all imports
    imports: List[ast.stmt] = [
        ast.ImportFrom(
            module="__future__", names=[ast.alias(name="annotations")], level=0
        )
    ]

    # Collect re-exported submodules (use `from anise import submod as submod` per PEP 484)
    handled_imports: Set[str] = set()
    for submod in sorted(reexported_submodules):
        imports.append(
            ast.ImportFrom(
                module="anise",
                names=[ast.alias(name=submod, asname=submod)],
                level=0,
            )
        )
        handled_imports.add(f"anise.{submod}")

    # Re-exported classes from sibling anise modules
    for src_mod, src_name, as_name in sorted(reexported_classes):
        imports.append(
            ast.ImportFrom(
                module=src_mod,
                names=[ast.alias(name=src_name, asname=as_name)],
                level=0,
            )
        )

    for t in sorted(types_to_import):
        if t in handled_imports:
            continue
        if t in ("typing", "numpy", "datetime"):
            imports.append(ast.Import(names=[ast.alias(name=t)]))
            continue

        if t.startswith("anise."):
            current_module = module.__name__
            if current_module == t:
                continue

            parts = t.split(".")
            # e.g. from anise import time  OR  from anise import Almanac
            imports.append(
                ast.ImportFrom(
                    module=parts[0], names=[ast.alias(name=parts[1])], level=0
                )
            )
        elif t == "anise":
            if module.__name__ != "anise":
                imports.append(ast.Import(names=[ast.alias(name="anise")]))
        else:
            imports.append(ast.Import(names=[ast.alias(name=t)]))

    return ast.Module(
        body=imports + classes + functions,
        type_ignores=[],
    )


def _parse_doc_param_types(
    doc: str,
    element_path: List[str],
    types_to_import: Set[str],
    errors: List[str],
) -> Tuple[Dict[str, ast.expr], Set[str]]:
    parsed_param_types: Dict[str, ast.expr] = {}
    optional_params: Set[str] = set()
    for match in re.findall(
        r"^ *:type *([a-zA-Z0-9_]+): *([^\n]*) *$", doc, re.MULTILINE
    ):
        pname, type_str = match[0], match[1].strip()
        if type_str.endswith(", optional"):
            optional_params.add(pname)
            type_str = type_str[:-10].strip()
        try:
            parsed_param_types[pname] = convert_type_from_doc(
                type_str, element_path, types_to_import
            )
        except ValueError as e:
            errors.append(str(e))
    return parsed_param_types, optional_params


def _annotation_allows_none(node: ast.AST) -> bool:
    if isinstance(node, ast.Name) and node.id == "None":
        return True
    if isinstance(node, ast.Constant) and node.value is None:
        return True
    if isinstance(node, ast.BinOp) and isinstance(node.op, ast.BitOr):
        return _annotation_allows_none(node.left) or _annotation_allows_none(node.right)
    if isinstance(node, ast.Subscript):
        if (
            isinstance(node.value, ast.Attribute)
            and node.value.attr == "Optional"
            and isinstance(node.value.value, ast.Name)
            and node.value.value.id == "typing"
        ):
            return True
    return False


def _wrap_optional(annotation: ast.expr, types_to_import: Set[str]) -> ast.expr:
    if _annotation_allows_none(annotation):
        return annotation
    types_to_import.add("typing")
    return ast.Subscript(
        value=path_to_type("typing", "Optional"),
        slice=annotation,
        ctx=ast.Load(),
    )


def class_stubs(
    cls_name: str,
    cls_def: Any,
    element_path: List[str],
    types_to_import: Set[str],
    errors: List[str],
    *,
    parent_cls: Any = None,
) -> ast.ClassDef:
    # Exception classes inherit from Exception (or their actual Python base) and omit
    # inherited BaseException/Exception internals.
    is_final_type = not bool(cls_def.__flags__ & (1 << 10))  # Py_TPFLAGS_BASETYPE

    if issubclass(cls_def, BaseException):
        exc_bases: List[ast.expr] = [
            path_to_type(b.__name__) for b in cls_def.__bases__ if b is not object
        ]
        doc = inspect.getdoc(cls_def)
        doc_comment = build_doc_comment(doc) if doc else None
        body: List[ast.stmt] = (
            [doc_comment] if doc_comment else [ast.Expr(value=ast.Constant(value=...))]
        )
        exc_decorators: List[ast.expr] = []
        if is_final_type:
            types_to_import.add("typing")
            exc_decorators.append(path_to_type("typing", "final"))
        return ast.ClassDef(
            cls_name,
            bases=exc_bases,
            keywords=[],
            body=body,
            decorator_list=exc_decorators,
        )

    attributes: List[ast.stmt] = []
    nested_classes: List[ast.stmt] = []
    methods: List[ast.stmt] = []
    magic_methods: List[ast.stmt] = []
    constants: List[ast.stmt] = []

    cls_doc = inspect.getdoc(cls_def) or ""
    # For nested complex-enum variant classes, PyO3 places docs on the variant class itself
    # rather than on individual field descriptors, so pull field types from the variant's :type: docs.
    variant_field_types: Dict[str, ast.expr] = {}
    variant_optional_fields: Set[str] = set()
    if parent_cls is not None and cls_doc:
        variant_field_types, variant_optional_fields = _parse_doc_param_types(
            cls_doc, element_path, types_to_import, errors
        )

    members = inspect.getmembers(cls_def)

    for member_name, member_value in members:
        current_element_path = [*element_path, member_name]

        # On nested complex-enum variant classes, only emit members actually defined on the
        # variant itself (not methods/classmethods inherited from the parent enum class).
        if parent_cls is not None and member_name not in cls_def.__dict__:
            continue

        if (
            parent_cls is not None
            and member_name == "__getitem__"
            and hasattr(cls_def, "__match_args__")
        ):
            # PyO3 auto-generates __getitem__(self, key: int, /) on tuple enum variants.
            match_args: Tuple[str, ...] = getattr(cls_def, "__match_args__", ())
            if not match_args:
                types_to_import.add("typing")
                ret_ann: ast.expr = path_to_type("typing", "NoReturn")
            else:
                elem_anns: List[ast.expr] = []
                seen_unparsed: Set[str] = set()
                for field_name in match_args:
                    if field_name not in variant_field_types:
                        # Error already recorded by __new__ / descriptor processing
                        elem_anns = []
                        break
                    ann = variant_field_types[field_name]
                    if field_name in variant_optional_fields:
                        ann = _wrap_optional(ann, types_to_import)
                    key_str = ast.unparse(ann)
                    if key_str not in seen_unparsed:
                        seen_unparsed.add(key_str)
                        elem_anns.append(ann)
                if not elem_anns:
                    continue
                ret_ann = (
                    elem_anns[0]
                    if len(elem_anns) == 1
                    else reduce(
                        lambda left, right: ast.BinOp(
                            left=left, op=ast.BitOr(), right=right
                        ),
                        elem_anns,
                    )
                )
            magic_methods.append(
                ast.FunctionDef(
                    name="__getitem__",
                    args=ast.arguments(
                        posonlyargs=[
                            ast.arg(arg="self", annotation=None),
                            ast.arg(arg="key", annotation=path_to_type("int")),
                        ],
                        args=[],
                        vararg=None,
                        kwonlyargs=[],
                        kw_defaults=[],
                        defaults=[],
                        kwarg=None,
                    ),
                    body=[ast.Expr(value=ast.Constant(value=...))],
                    decorator_list=[],
                    returns=ret_ann,
                    lineno=0,
                )
            )
            continue

        if member_name == "__init__":
            # Only emit __init__ if the class actually defines a custom __init__
            if member_value == OBJECT_MEMBERS.get("__init__"):
                continue
            methods.extend(
                function_stubs(
                    member_name,
                    member_value,
                    current_element_path,
                    types_to_import,
                    errors,
                    in_class=True,
                    cls_def=cls_def,
                )
            )
        elif member_name == "__new__":
            # Only emit __new__ if the class defines a custom constructor
            base_new = parent_cls.__new__ if parent_cls is not None else object.__new__
            if member_value == object.__new__ or (
                parent_cls is not None and member_value == base_new
            ):
                continue
            methods.extend(
                function_stubs(
                    member_name,
                    cls_def,
                    current_element_path,
                    types_to_import,
                    errors,
                    in_class=True,
                    cls_def=cls_def,
                )
            )
        elif (
            member_value == OBJECT_MEMBERS.get(member_name)
            or BUILTINS.get(member_name, ()) is None
        ):
            continue
        elif not member_name.startswith("_") and inspect.isclass(member_value):
            nested_classes.append(
                class_stubs(
                    member_name,
                    member_value,
                    current_element_path,
                    types_to_import,
                    errors,
                    parent_cls=cls_def,
                )
            )
        elif inspect.isdatadescriptor(member_value):
            fallback_ann: Optional[ast.expr] = None
            if member_name in variant_field_types:
                fallback_ann = variant_field_types[member_name]
                if member_name in variant_optional_fields:
                    fallback_ann = _wrap_optional(fallback_ann, types_to_import)
            attributes.extend(
                data_descriptor_stub(
                    member_name,
                    member_value,
                    current_element_path,
                    types_to_import,
                    errors,
                    fallback_annotation=fallback_ann,
                )
            )
        elif inspect.isroutine(member_value) or inspect.isbuiltin(member_value):
            target_list = magic_methods if member_name.startswith("__") else methods
            target_list.extend(
                function_stubs(
                    member_name,
                    member_value,
                    current_element_path,
                    types_to_import,
                    errors,
                    in_class=True,
                    cls_def=cls_def,
                )
            )
        elif member_name == "__match_args__":
            constants.append(
                ast.AnnAssign(
                    target=ast.Name(id=member_name, ctx=ast.Store()),
                    annotation=ast.Subscript(
                        value=path_to_type("tuple"),
                        slice=ast.Tuple(
                            elts=[path_to_type("str"), ast.Constant(value=...)],
                            ctx=ast.Load(),
                        ),
                        ctx=ast.Load(),
                    ),
                    value=ast.Constant(member_value),
                    simple=1,
                )
            )
        elif member_value is not None and not member_name.startswith("_"):
            try:
                annotation = concatenated_path_to_type(
                    member_value.__class__.__name__,
                    current_element_path,
                    types_to_import,
                )
                constants.append(
                    ast.AnnAssign(
                        target=ast.Name(id=member_name, ctx=ast.Store()),
                        annotation=annotation,
                        value=ast.Constant(value=...),
                        simple=1,
                    )
                )
            except ValueError as e:
                errors.append(str(e))

    doc = inspect.getdoc(cls_def)
    doc_comment = build_doc_comment(doc) if doc else None

    bases: List[ast.expr] = []
    if parent_cls is not None:
        bases.append(path_to_type(parent_cls.__name__))

    decorators: List[ast.expr] = []
    if is_final_type:
        types_to_import.add("typing")
        decorators.append(path_to_type("typing", "final"))

    class_body: List[ast.stmt] = (
        ([doc_comment] if doc_comment else [])
        + attributes
        + nested_classes
        + methods
        + magic_methods
        + constants
    )
    if not class_body:
        class_body = [ast.Expr(value=ast.Constant(value=...))]

    return ast.ClassDef(
        cls_name,
        bases=bases,
        keywords=[],
        body=class_body,
        decorator_list=decorators,
    )


def data_descriptor_stub(
    data_desc_name: str,
    data_desc_def: Any,
    element_path: List[str],
    types_to_import: Set[str],
    errors: List[str],
    *,
    fallback_annotation: Optional[ast.expr] = None,
) -> List[ast.stmt]:
    annotation: Optional[ast.expr] = None
    doc_comment_text: Optional[str] = None

    doc = inspect.getdoc(data_desc_def)
    if doc is not None:
        m_rtype = re.findall(r"^ *:rtype: *([^\n]*) *$", doc, re.MULTILINE)
        if len(m_rtype) == 1:
            try:
                annotation = convert_type_from_doc(
                    m_rtype[0], element_path, types_to_import
                )
            except ValueError as e:
                errors.append(str(e))
                return []
        elif len(m_rtype) > 1:
            errors.append(
                f"Multiple return type annotations found with :rtype: in {'.'.join(element_path)}"
            )
            return []

        m_ret = re.findall(r"^ *:return: *(.*) *$", doc, re.MULTILINE)
        if len(m_ret) == 1:
            doc_comment_text = m_ret[0]
        elif len(m_ret) > 1:
            errors.append(
                f"Multiple return annotations found with :return: in {'.'.join(element_path)} documentation"
            )
            return []

    if annotation is None:
        annotation = fallback_annotation

    if annotation is None:
        errors.append(
            f"Attribute {'.'.join(element_path)} has no :rtype: type definition in its documentation"
        )
        return []

    assign = ast.AnnAssign(
        target=ast.Name(id=data_desc_name, ctx=ast.Store()),
        annotation=annotation,
        simple=1,
    )
    doc_comment = build_doc_comment(doc_comment_text) if doc_comment_text else None
    return [assign, doc_comment] if doc_comment else [assign]


def _build_explicit_function_stubs(
    fn_name: str,
    doc: Optional[str],
    element_path: List[str],
    sigs: List[ExplicitSig],
    types_to_import: Set[str],
    errors: List[str],
    *,
    in_class: bool,
) -> List[ast.FunctionDef]:
    result: List[ast.FunctionDef] = []
    is_overloaded = len(sigs) > 1
    if is_overloaded:
        types_to_import.add("typing")

    for idx, esig in enumerate(sigs):
        decorators: List[ast.expr] = []
        if is_overloaded:
            decorators.append(path_to_type("typing", "overload"))
        if esig.is_class:
            decorators.append(ast.Name(id="classmethod", ctx=ast.Load()))
        elif esig.is_static:
            decorators.append(ast.Name(id="staticmethod", ctx=ast.Load()))

        posonlyargs: List[ast.arg] = []
        args: List[ast.arg] = []
        defaults: List[ast.expr] = []

        first_arg: Optional[ast.arg] = None
        if in_class and not esig.is_static:
            if fn_name == "__new__" or esig.is_class:
                first_arg = ast.arg(arg="cls", annotation=None)
            else:
                first_arg = ast.arg(arg="self", annotation=None)

        if first_arg is not None:
            if esig.posonly and esig.params:
                posonlyargs.append(first_arg)
            else:
                args.append(first_arg)

        for pname, ptype_str in esig.params:
            try:
                ann = convert_type_from_doc(ptype_str, element_path, types_to_import)
            except ValueError as e:
                errors.append(str(e))
                continue
            p_arg = ast.arg(arg=pname, annotation=ann)
            if esig.posonly:
                posonlyargs.append(p_arg)
            else:
                args.append(p_arg)
            if pname in esig.defaults:
                defaults.append(ast.Constant(esig.defaults[pname]))

        ret_ann: Optional[ast.expr] = None
        try:
            ret_ann = convert_type_from_doc(esig.returns, element_path, types_to_import)
        except ValueError as e:
            errors.append(str(e))

        body: List[ast.stmt] = []
        if idx == 0 and doc is not None:
            doc_comment = build_doc_comment(doc)
            if doc_comment is not None:
                body.append(doc_comment)
        if not body:
            body = [ast.Expr(value=ast.Constant(value=...))]

        result.append(
            ast.FunctionDef(
                name=fn_name,
                args=ast.arguments(
                    posonlyargs=posonlyargs,
                    args=args,
                    vararg=None,
                    kwonlyargs=[],
                    kw_defaults=[],
                    defaults=defaults,
                    kwarg=None,
                ),
                body=body,
                decorator_list=decorators,
                returns=ret_ann,
                lineno=0,
            )
        )
    return result


def function_stubs(
    fn_name: str,
    fn_def: Any,
    element_path: List[str],
    types_to_import: Set[str],
    errors: List[str],
    *,
    in_class: bool,
    cls_def: Any = None,
) -> List[ast.FunctionDef]:
    fqn = ".".join(element_path)
    doc = inspect.getdoc(fn_def)

    if fqn in EXPLICIT_SIGNATURES:
        return _build_explicit_function_stubs(
            fn_name,
            doc,
            element_path,
            EXPLICIT_SIGNATURES[fqn],
            types_to_import,
            errors,
            in_class=in_class,
        )

    body: List[ast.stmt] = []
    if doc is not None:
        doc_comment = build_doc_comment(doc)
        if doc_comment is not None:
            body.append(doc_comment)

    decorator_list: List[ast.expr] = []
    is_static = False
    is_class = False

    if in_class and fn_name != "__new__":
        raw_attr = cls_def.__dict__.get(fn_name) if cls_def is not None else None
        if isinstance(raw_attr, (classmethod, types.ClassMethodDescriptorType)):
            decorator_list.append(ast.Name(id="classmethod", ctx=ast.Load()))
            is_class = True
        elif isinstance(raw_attr, staticmethod):
            decorator_list.append(ast.Name(id="staticmethod", ctx=ast.Load()))
            is_static = True
        else:
            try:
                sig = inspect.signature(fn_def)
                params = list(sig.parameters.values())
                if params and params[0].name == "cls":
                    decorator_list.append(ast.Name(id="classmethod", ctx=ast.Load()))
                    is_class = True
                elif hasattr(fn_def, "__self__") and isinstance(fn_def.__self__, type):
                    decorator_list.append(ast.Name(id="staticmethod", ctx=ast.Load()))
                    is_static = True
            except ValueError:
                pass

    args_ast = arguments_stub(
        fn_name,
        fn_def,
        doc or "",
        element_path,
        types_to_import,
        errors,
        in_class,
        is_static,
        is_class,
    )
    returns_ast = returns_stub(
        fn_name,
        doc or "",
        element_path,
        types_to_import,
        errors,
        in_class,
    )

    return [
        ast.FunctionDef(
            fn_name,
            args_ast,
            body or [ast.Expr(value=ast.Constant(value=...))],
            decorator_list=decorator_list,
            returns=returns_ast,
            lineno=0,
        )
    ]


def arguments_stub(
    callable_name: str,
    callable_def: Any,
    doc: str,
    element_path: List[str],
    types_to_import: Set[str],
    errors: List[str],
    in_class: bool,
    is_static: bool,
    is_class: bool,
) -> ast.arguments:
    builtin = BUILTINS.get(callable_name)
    try:
        sig = inspect.signature(callable_def)
        real_parameters: Mapping[str, inspect.Parameter] = sig.parameters
    except (ValueError, TypeError) as exc:
        fallback_args: List[ast.arg] = []
        if in_class and not is_static:
            if callable_name == "__new__" or is_class:
                fallback_args.append(ast.arg(arg="cls", annotation=None))
            else:
                fallback_args.append(ast.arg(arg="self", annotation=None))

        if isinstance(builtin, tuple):
            for i, t in enumerate(builtin[0]):
                fallback_args.append(ast.arg(arg=f"arg{i}", annotation=t))
            return ast.arguments(
                posonlyargs=[],
                args=fallback_args,
                vararg=None,
                kwonlyargs=[],
                kw_defaults=[],
                defaults=[],
                kwarg=None,
            )

        errors.append(f"Could not inspect signature of {'.'.join(element_path)}: {exc}")
        return ast.arguments(
            posonlyargs=[],
            args=fallback_args,
            vararg=None,
            kwonlyargs=[],
            kw_defaults=[],
            defaults=[],
            kwarg=None,
        )

    modified_parameters = dict(real_parameters)
    if in_class:
        if callable_name == "__init__":
            if "self" not in modified_parameters:
                modified_parameters = {
                    "self": inspect.Parameter(
                        "self", inspect.Parameter.POSITIONAL_OR_KEYWORD
                    ),
                    **modified_parameters,
                }
        elif callable_name == "__new__":
            if "cls" not in modified_parameters:
                modified_parameters = {
                    "cls": inspect.Parameter(
                        "cls", inspect.Parameter.POSITIONAL_OR_KEYWORD
                    ),
                    **modified_parameters,
                }
        elif not is_static and not any(
            p.name in ("self", "cls") for p in real_parameters.values()
        ):
            first_name = "cls" if is_class else "self"
            modified_parameters = {
                first_name: inspect.Parameter(
                    first_name, inspect.Parameter.POSITIONAL_OR_KEYWORD
                ),
                **modified_parameters,
            }

    parsed_param_types: Dict[str, ast.expr] = {}
    optional_params: Set[str] = set()

    if isinstance(builtin, tuple):
        param_names = list(modified_parameters.keys())
        if param_names and param_names[0] in ("self", "cls"):
            del param_names[0]
        for name, t in zip(param_names, builtin[0]):
            parsed_param_types[name] = t

    # Parse :type param: annotations from docstring
    doc_param_types, doc_optional_params = _parse_doc_param_types(
        doc, element_path, types_to_import, errors
    )
    for pname, ptype in doc_param_types.items():
        if pname not in modified_parameters:
            errors.append(
                f"Parameter '{pname}' of {'.'.join(element_path)} "
                f"is defined in the documentation but not in the function signature "
                f"(signature parameters: {[p for p in modified_parameters if p not in ('self', 'cls')]})"
            )
            continue
        parsed_param_types[pname] = ptype
    optional_params.update(doc_optional_params)

    has_non_self_posonly = any(
        p.kind == inspect.Parameter.POSITIONAL_ONLY and p.name not in ("self", "cls")
        for p in modified_parameters.values()
    )

    posonlyargs: List[ast.arg] = []
    args: List[ast.arg] = []
    vararg: Optional[ast.arg] = None
    kwonlyargs: List[ast.arg] = []
    kw_defaults: List[Optional[ast.expr]] = []
    kwarg: Optional[ast.arg] = None
    defaults: List[ast.expr] = []

    for param in modified_parameters.values():
        if param.name in ("self", "cls"):
            param_ast = ast.arg(arg=param.name, annotation=None)
        elif param.name not in parsed_param_types:
            errors.append(
                f"Parameter '{param.name}' of {'.'.join(element_path)} "
                "has no :type: definition in the function documentation"
            )
            continue
        else:
            annotation = parsed_param_types[param.name]
            if param.name in optional_params or param.default is None:
                annotation = _wrap_optional(annotation, types_to_import)
            param_ast = ast.arg(arg=param.name, annotation=annotation)

        has_default = param.default is not inspect.Parameter.empty
        default_ast: Optional[ast.expr] = (
            ast.Constant(param.default) if has_default else None
        )

        if param.kind == inspect.Parameter.POSITIONAL_ONLY:
            if has_non_self_posonly:
                posonlyargs.append(param_ast)
            else:
                args.append(param_ast)
            if default_ast is not None:
                defaults.append(default_ast)
        elif param.kind == inspect.Parameter.POSITIONAL_OR_KEYWORD:
            args.append(param_ast)
            if default_ast is not None:
                defaults.append(default_ast)
        elif param.kind == inspect.Parameter.VAR_POSITIONAL:
            vararg = param_ast
        elif param.kind == inspect.Parameter.KEYWORD_ONLY:
            kwonlyargs.append(param_ast)
            kw_defaults.append(default_ast)
        elif param.kind == inspect.Parameter.VAR_KEYWORD:
            kwarg = param_ast

    return ast.arguments(
        posonlyargs=posonlyargs,
        args=args,
        vararg=vararg,
        kwonlyargs=kwonlyargs,
        kw_defaults=kw_defaults,
        defaults=defaults,
        kwarg=kwarg,
    )


def returns_stub(
    callable_name: str,
    doc: str,
    element_path: List[str],
    types_to_import: Set[str],
    errors: List[str],
    in_class: bool = False,
) -> Optional[ast.expr]:
    if callable_name == "__new__":
        # Returns the class itself (e.g. `Frame`, or `Condition.Between` for nested variants)
        if len(element_path) >= 3:
            return path_to_type(*element_path[1:-1])
        errors.append(f"Cannot determine return type of {'.'.join(element_path)}")
        return None

    m = re.findall(r"^ *:rtype: *([^\n]*) *$", doc, re.MULTILINE)
    if len(m) == 0:
        builtin = BUILTINS.get(callable_name)
        if isinstance(builtin, tuple) and builtin[1] is not None:
            return builtin[1]
        errors.append(
            f"Callable {'.'.join(element_path)} has no :rtype: definition in its documentation"
        )
        return None
    if len(m) > 1:
        errors.append(
            f"Multiple return type annotations found with :rtype: for {'.'.join(element_path)}"
        )
        return None
    try:
        return convert_type_from_doc(m[0], element_path, types_to_import)
    except ValueError as e:
        errors.append(str(e))
        return None


def convert_type_from_doc(
    type_str: str, element_path: List[str], types_to_import: Set[str]
) -> ast.expr:
    type_str = type_str.strip()
    if not type_str:
        raise ValueError(f"Empty type annotation in {'.'.join(element_path)}")
    return parse_type_to_ast(type_str, element_path, types_to_import)


def parse_type_to_ast(
    type_str: str, element_path: List[str], types_to_import: Set[str]
) -> ast.expr:
    type_mapping, _ = get_type_registry()

    if type_str in type_mapping:
        type_str = type_mapping[type_str]

    # Tokenize
    tokens: List[str] = []
    current_token = ""
    for c in type_str:
        if (
            "a" <= c <= "z"
            or "A" <= c <= "Z"
            or "0" <= c <= "9"
            or c == "_"
            or c == "."
        ):
            current_token += c
        else:
            if current_token:
                tokens.append(current_token)
            current_token = ""
            if c != " ":
                tokens.append(c)
    if current_token:
        tokens.append(current_token)

    # Parse nested brackets
    stack: List[List[Any]] = [[]]
    for token in tokens:
        if token == "[":
            children: List[Any] = []
            stack[-1].append(children)
            stack.append(children)
        elif token == "]":
            if len(stack) <= 1:
                raise ValueError(
                    f"Unmatched ']' in type '{type_str}' used by {'.'.join(element_path)}"
                )
            stack.pop()
        else:
            stack[-1].append(token)

    if len(stack) != 1:
        raise ValueError(
            f"Unclosed '[' in type '{type_str}' used by {'.'.join(element_path)}"
        )

    def parse_sequence(sequence: List[Any]) -> ast.expr:
        # 1. Handle commas first: split into distinct arguments
        args: List[List[Any]] = [[]]
        for e in sequence:
            if e == ",":
                args.append([])
            else:
                args[-1].append(e)

        args = [a for a in args if a]
        if not args:
            raise ValueError(
                f"Empty type sequence in '{type_str}' used by {'.'.join(element_path)}"
            )

        if len(args) > 1:
            return ast.Tuple(elts=[parse_sequence(arg) for arg in args], ctx=ast.Load())

        # 2. Handle union ("or" / "|") within a single argument
        actual_sequence = args[0]
        or_groups: List[List[Any]] = [[]]
        for e in actual_sequence:
            if e in ("or", "|"):
                or_groups.append([])
            else:
                or_groups[-1].append(e)

        new_elements: List[ast.expr] = []
        for group in or_groups:
            if len(group) == 1 and isinstance(group[0], str):
                new_elements.append(
                    concatenated_path_to_type(group[0], element_path, types_to_import)
                )
            elif (
                len(group) == 2
                and isinstance(group[0], str)
                and isinstance(group[1], list)
            ):
                new_elements.append(
                    ast.Subscript(
                        value=concatenated_path_to_type(
                            group[0], element_path, types_to_import
                        ),
                        slice=parse_sequence(group[1]),
                        ctx=ast.Load(),
                    )
                )
            else:
                raise ValueError(
                    f"Not able to parse type fragment '{group}' in '{type_str}' used by {'.'.join(element_path)}"
                )

        if len(new_elements) == 1:
            return new_elements[0]

        return reduce(
            lambda left, right: ast.BinOp(left=left, op=ast.BitOr(), right=right),
            new_elements,
        )

    return parse_sequence(stack[0])


def concatenated_path_to_type(
    path: str, element_path: List[str], types_to_import: Set[str]
) -> ast.expr:
    if path == "...":
        return ast.Constant(value=...)

    type_mapping, known_anise_types = get_type_registry()

    if path in type_mapping:
        path = type_mapping[path]

    if path in BUILTIN_TYPES:
        return path_to_type(path)

    if path == "numpy.ndarray":
        types_to_import.add("numpy")
        return path_to_type("numpy", "ndarray")

    if path.startswith("typing."):
        attr = path[len("typing.") :]
        if attr == "Any":
            raise ValueError(
                f"Disallowed 'typing.Any' used by {'.'.join(element_path)}; specify a concrete type"
            )
        if not hasattr(typing, attr):
            raise ValueError(
                f"Unknown typing attribute '{path}' used by {'.'.join(element_path)}"
            )
        types_to_import.add("typing")
        return path_to_type("typing", attr)

    if path.startswith("datetime."):
        attr = path[len("datetime.") :]
        if not hasattr(datetime, attr):
            raise ValueError(
                f"Unknown datetime attribute '{path}' used by {'.'.join(element_path)}"
            )
        types_to_import.add("datetime")
        return path_to_type("datetime", attr)

    current_module = element_path[0]

    if path.startswith("anise."):
        if path not in known_anise_types:
            raise ValueError(
                f"Unknown anise type '{path}' used by {'.'.join(element_path)}"
            )

        # Local type in the current module (including nested variant classes)
        if path.startswith(current_module + "."):
            remainder = path[len(current_module) + 1 :]
            # Make sure remainder isn't a submodule reference when current_module == "anise"
            rem_parts = remainder.split(".")
            if (
                current_module != "anise"
                or f"anise.{rem_parts[0]}" not in ANISE_MODULES
            ):
                return path_to_type(*rem_parts)

        subparts = path.split(".")
        if len(subparts) >= 2:
            # e.g. anise.Almanac -> from anise import Almanac -> Almanac
            # e.g. anise.time.Epoch -> from anise import time -> time.Epoch
            # e.g. anise.analysis.Condition.Between -> from anise import analysis -> analysis.Condition.Between
            types_to_import.add(".".join(subparts[:2]))
            return path_to_type(*subparts[1:])

    raise ValueError(
        f"Unknown or unmapped type '{path}' used by {'.'.join(element_path)}"
    )


def build_doc_comment(doc: str) -> Optional[ast.Expr]:
    lines = [line.strip() for line in doc.split("\n")]
    clean_lines = []
    for line in lines:
        if line.startswith((":type", ":rtype")):
            continue
        clean_lines.append(line)
    text = "\n".join(clean_lines).strip()
    return ast.Expr(value=ast.Constant(text)) if text else None


def format_with_ruff(file: str) -> None:
    subprocess.check_call([sys.executable, "-m", "ruff", "format", file])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(
        description="Extract Python type stub from a python module."
    )
    parser.add_argument(
        "module_name", help="Name of the Python module for which to generate stubs"
    )
    parser.add_argument(
        "out",
        help="Path of the Python stub file to write to",
    )
    parser.add_argument(
        "--ruff", help="Formats the generated stubs using Ruff", action="store_true"
    )
    args = parser.parse_args()
    stub_content = ast.unparse(module_stubs(importlib.import_module(args.module_name)))
    with open(args.out, "wt", encoding="utf-8") as f:
        f.write(stub_content)
        f.write("\n")
    if args.ruff:
        format_with_ruff(args.out)
