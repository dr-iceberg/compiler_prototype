use crate::{
    ast::NodeId,
    common::SemanticInfo,
    grammar::{DeclKind, Expr, Parameter, StmtKind},
};
use std::{collections::HashMap, error::Error, fmt::Display};

use crate::grammar::{BinOp, Decl, ExprKind, Function, Literal, Program, Stmt, Type, UnaryOp};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Symbol {
    Variable(NodeId),
    Function(NodeId),
}

/// Scope holds symbol names (`String`) and corresponding `Symbol` entries
#[derive(Debug, Clone, Default)]
pub struct Scope {
    symbols: HashMap<String, Symbol>,
}

impl Scope {
    /// Adds a symbol to scope. If a symbol with that name already exists
    /// it returns a `SemanticError` and doesn't do anything.
    pub fn add_symbol(&mut self, name: String, symbol: Symbol) -> Result<(), SemanticError> {
        if self.symbols.contains_key(&name) {
            return Err(SemanticError::SymbolDefinedMultipleTimes(name));
        }
        self.symbols.insert(name, symbol);
        Ok(())
    }

    /// Same as `add_symbol` but allows shadowing
    pub fn add_symbol_shadow(&mut self, name: String, symbol: Symbol) {
        self.symbols.insert(name, symbol);
    }

    pub fn get_symbol(&self, name: &str) -> Option<&Symbol> {
        self.symbols.get(name)
    }

    pub fn add_function_params_to_scope(
        &mut self,
        params: &[Parameter],
    ) -> Result<(), SemanticError> {
        for param in params {
            self.add_symbol(param.name.clone(), Symbol::Variable(param.id))?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FunctionSignature {
    pub params: Vec<Type>,
    pub return_type: Type,
}

pub struct SemanticAnalyzer {
    semantic_info: SemanticInfo,
    scopes: Vec<Scope>,
}

impl SemanticAnalyzer {
    pub fn new() -> Self {
        Self {
            semantic_info: SemanticInfo::default(),
            scopes: Vec::new(),
        }
    }

    pub fn check_program(&mut self, program: &Program) -> Result<SemanticInfo, Vec<SemanticError>> {
        self.enter_scope();
        let mut errors: Vec<SemanticError> = Vec::new();
        self.collect_function_signatures(&program.declarations);
        for decl in &program.declarations {
            match &decl.kind {
                DeclKind::Function(function) => {
                    if let Err(error) = self
                        .get_current_scope()
                        .add_symbol(function.name.clone(), Symbol::Function(function.id))
                    {
                        errors.push(error);
                    }
                    if let Err(errs) = self.check_function(function) {
                        errors.extend(errs);
                    }
                }
            }
        }
        self.leave_scope();
        if errors.is_empty() {
            Ok(self.semantic_info.clone())
        } else {
            Err(errors)
        }
    }

    fn enter_scope(&mut self) {
        self.scopes.push(Scope::default());
    }

    fn leave_scope(&mut self) {
        self.scopes.pop();
    }

    fn get_current_scope(&mut self) -> &mut Scope {
        self.scopes.last_mut().expect("Could not retrieve a scope")
    }

    fn resolve_symbol(&self, name: &str) -> Option<&Symbol> {
        for scope in self.scopes.iter().rev() {
            if let Some(symbol) = scope.get_symbol(name) {
                return Some(symbol);
            }
        }
        None
    }

    fn add_variable(&mut self, id: NodeId, name: String, ty: Type) {
        let scope = self.get_current_scope();
        scope.add_symbol_shadow(name, Symbol::Variable(id));
        self.semantic_info.add_type(id, ty);
    }

    fn add_params(&mut self, params: &[Parameter]) -> Result<(), SemanticError> {
        self.get_current_scope()
            .add_function_params_to_scope(params)?;
        self.semantic_info.add_function_params(params);
        Ok(())
    }

    fn collect_function_signatures(&mut self, declatarations: &Vec<Decl>) {
        for decl in declatarations {
            match &decl.kind {
                DeclKind::Function(function) => {
                    let mut params: Vec<Type> = Vec::new();
                    for param in &function.parameters {
                        params.push(param.ty.clone());
                    }
                    let function_signature = FunctionSignature {
                        params,
                        return_type: function.return_type.clone(),
                    };
                    self.semantic_info
                        .add_function_signature(function.id, function_signature);
                }
            }
        }
    }

    fn check_function(&mut self, function: &Function) -> Result<(), Vec<SemanticError>> {
        let mut errors: Vec<SemanticError> = Vec::new();
        self.enter_scope();
        if let Err(error) = self.add_params(&function.parameters) {
            errors.push(error);
        }
        if let Err(errs) = self.check_function_statements(function) {
            errors.extend(errs);
        }
        self.leave_scope();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    fn check_function_statements(&mut self, function: &Function) -> Result<(), Vec<SemanticError>> {
        let mut errors: Vec<SemanticError> = Vec::new();
        // if let Err(err) = self.check_function_return_type(function) {
        //     errors.push(err);
        // }
        for stmt in &function.body {
            match &stmt.kind {
                StmtKind::Return(expr) => {
                    if let Err(err) = self.check_function_return_stmt(function, expr) {
                        errors.push(err);
                    }
                }
                StmtKind::LetAssign { id, name, expr } => {
                    if let Err(err) = self.check_let_assign_stmt(id, name.clone(), expr) {
                        errors.push(err);
                    }
                }
                StmtKind::Expr(_) => {
                    unimplemented!()
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    fn check_let_assign_stmt(
        &mut self,
        id: &NodeId,
        name: String,
        expr: &Expr,
    ) -> Result<(), SemanticError> {
        let ty = self.infer_expr_type(expr)?;
        self.add_variable(*id, name, ty);
        Ok(())
    }

    #[allow(unused)]
    fn check_function_return_type(&mut self, function: &Function) -> Result<(), SemanticError> {
        todo!()
    }

    fn check_function_return_stmt(
        &mut self,
        function: &Function,
        expr: &Expr,
    ) -> Result<(), SemanticError> {
        match self.infer_expr_type(expr) {
            Ok(actual_type) => {
                if actual_type != function.return_type {
                    return Err(SemanticError::FunctionReturnTypeMismatch(
                        function.name.clone(),
                    ));
                }
            }
            Err(err) => {
                return Err(err);
            }
        }
        Ok(())
    }

    fn infer_expr_type(&mut self, expr: &Expr) -> Result<Type, SemanticError> {
        let ty = match &expr.kind {
            ExprKind::Literal(literal) => match literal {
                Literal::Interger(_) => Type::Int,
                Literal::Float(_) => Type::Float,
                Literal::Bool(_) => Type::Bool,
                Literal::String(_) => Type::String,
            },
            ExprKind::Binary { left, op, right } => {
                let lhs = self.infer_expr_type(left)?;
                let rhs = self.infer_expr_type(right)?;
                match op {
                    BinOp::Add => match (lhs.clone(), rhs.clone()) {
                        (Type::Int, Type::Int) => Type::Int,
                        (Type::Float, Type::Float) => Type::Float,
                        (Type::String, Type::String) => Type::String,
                        _ => {
                            return Err(SemanticError::TypeMismatchInExpr(
                                lhs,
                                rhs,
                                expr.kind.clone(),
                            ));
                        }
                    },
                    BinOp::Subtract | BinOp::Multiply | BinOp::Divide => {
                        match (lhs.clone(), rhs.clone()) {
                            (Type::Int, Type::Int) => Type::Int,
                            (Type::Float, Type::Float) => Type::Float,
                            _ => {
                                return Err(SemanticError::TypeMismatchInExpr(
                                    lhs,
                                    rhs,
                                    expr.kind.clone(),
                                ));
                            }
                        }
                    }
                    BinOp::Greater | BinOp::GreaterEqual | BinOp::Less | BinOp::LessEqual => {
                        match (lhs.clone(), rhs.clone()) {
                            (Type::Int, Type::Int) => Type::Bool,
                            (Type::Float, Type::Float) => Type::Bool,
                            _ => {
                                return Err(SemanticError::TypeMismatchInExpr(
                                    lhs,
                                    rhs,
                                    expr.kind.clone(),
                                ));
                            }
                        }
                    }
                    BinOp::Equal | BinOp::NotEqual => match (lhs.clone(), rhs.clone()) {
                        (Type::Int, Type::Int) => Type::Bool,
                        (Type::Float, Type::Float) => Type::Bool,
                        (Type::Bool, Type::Bool) => Type::Bool,
                        _ => {
                            return Err(SemanticError::TypeMismatchInExpr(
                                lhs,
                                rhs,
                                expr.kind.clone(),
                            ));
                        }
                    },
                }
            }
            ExprKind::Unary { op, expr } => {
                let ty = self.infer_expr_type(expr)?;
                match op {
                    UnaryOp::Negate => match ty {
                        Type::Int | Type::Float => ty,
                        _ => return Err(SemanticError::InvalidUnaryOperand(op.clone(), ty)),
                    },
                    UnaryOp::Not => match ty {
                        Type::Bool => Type::Bool,
                        _ => return Err(SemanticError::InvalidUnaryOperand(op.clone(), ty)),
                    },
                }
            }
            ExprKind::Identifier { id, name } => match self.resolve_symbol(name) {
                Some(Symbol::Variable(resolved_id)) => {
                    let resolved_id = *resolved_id;
                    let ty = self
                        .semantic_info
                        .get_type(&resolved_id)
                        .expect("Could not resolve symbol")
                        .clone();
                    self.semantic_info.add_resolved_symbol(*id, resolved_id);
                    ty
                }
                Some(Symbol::Function(_)) | None => {
                    return Err(SemanticError::UnknownVariableInExpr(
                        name.clone(),
                        expr.kind.clone(),
                    ));
                }
            },
            ExprKind::Call { id, name, args } => {
                //todo!("Check if provided argument types match the function argument types")
                let mut arg_types: Vec<Type> = Vec::new();
                for arg in args {
                    arg_types.push(self.infer_expr_type(arg)?);
                }
                let resolved_id = match self.resolve_symbol(name) {
                    Some(Symbol::Function(resolved_id)) => *resolved_id,
                    Some(Symbol::Variable(_)) | None => {
                        return Err(SemanticError::SymbolNotDefined(name.clone()));
                    }
                };
                let function_sig = self
                    .semantic_info
                    .get_function_signature(&resolved_id)
                    .expect("Could not retrieve function signature");
                let ty = function_sig.return_type.clone();
                let expected_arg_count = function_sig.params.len();
                let received_arg_count = arg_types.len();
                if received_arg_count == expected_arg_count {
                    for (i, ty) in arg_types.iter().enumerate() {
                        if *ty != function_sig.params[i] {
                            return Err(SemanticError::IncorrectFunctionArgumentType(
                                expr.kind.clone(),
                                function_sig.params[i].clone(),
                                arg_types[i].clone(),
                            ));
                        }
                    }
                    self.semantic_info.add_resolved_symbol(*id, resolved_id);
                    ty
                } else {
                    return Err(SemanticError::InvalidNumberOfFunctionArguments(
                        expr.kind.clone(),
                        expected_arg_count,
                        received_arg_count,
                    ));
                }
            }
        };
        self.semantic_info.add_type(expr.id, ty.clone());
        Ok(ty)
    }

    #[allow(unused)]
    fn check_stmt(stmt: &Stmt) {
        todo!()
    }
}

impl Default for SemanticAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug)]
pub enum SemanticError {
    FunctionReturnTypeMismatch(String),
    MainFunctionInvalidReturnType(Type),
    InvalidBinaryOperands(BinOp, Type, Type),
    TypeMismatchInExpr(Type, Type, ExprKind),
    InvalidUnaryOperand(UnaryOp, Type),
    UnknownVariableInExpr(String, ExprKind),
    InvalidNumberOfFunctionArguments(ExprKind, usize, usize),
    IncorrectFunctionArgumentType(ExprKind, Type, Type),
    SymbolDefinedMultipleTimes(String),
    SymbolNotDefined(String),
}

impl Display for SemanticError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::FunctionReturnTypeMismatch(id) => {
                write!(f, "Return type mismatch in function {id}")
            }
            Self::MainFunctionInvalidReturnType(ty) => {
                write!(
                    f,
                    "Invalid return type in function 'main'. Expected '{:#?}' found '{:#?}'.",
                    Type::Int,
                    ty
                )
            }
            Self::InvalidBinaryOperands(op, lhs, rhs) => {
                write!(
                    f,
                    "Invalid binary operands '{:#?}' and '{:#?}' in binary operation '{:#?}'",
                    lhs, rhs, op
                )
            }
            Self::TypeMismatchInExpr(ty1, ty2, expr) => {
                write!(
                    f,
                    "Type mismatch in expression: '{:#?}'\ntype1: '{:#?}' type2: '{:#?}' ",
                    expr, ty1, ty2
                )
            }
            Self::InvalidUnaryOperand(op, ty) => {
                write!(
                    f,
                    "Invalid unary operand '{:#?}' in unary operation '{:#?}'",
                    ty, op
                )
            }
            Self::UnknownVariableInExpr(id, expr) => {
                write!(
                    f,
                    "Unknown variable '{:#?}' in expression '{:#?}'",
                    id, expr
                )
            }
            Self::InvalidNumberOfFunctionArguments(expr, expected, got) => {
                write!(
                    f,
                    "Invalid number of arguments in function: {:#?}\nexpected: {}\ngot: {}",
                    expr, expected, got
                )
            }
            Self::IncorrectFunctionArgumentType(expr, expected, got) => {
                write!(
                    f,
                    "Incorrect argument type in function {:#?}\nexpected {:#?}\ngot: {:#?}",
                    expr, expected, got
                )
            }
            Self::SymbolDefinedMultipleTimes(name) => {
                write!(f, "Symbol {:#?} was already defined", name)
            }
            Self::SymbolNotDefined(name) => {
                write!(f, "Symbol {:#?} is undefined", name)
            }
        }
    }
}

impl Error for SemanticError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{file::SourceFile, parser::Parser, tokenize::Lexer};

    fn analyze_source(src: &str) -> Result<SemanticInfo, Vec<SemanticError>> {
        let file = SourceFile::from_string(src.to_string());
        let tokens = Lexer::new(&file).tokenize().expect("lexing failed");
        let program = Parser::new(tokens, &file)
            .parse_program()
            .expect("parsing failed");
        SemanticAnalyzer::default().check_program(&program)
    }

    #[test]
    fn calling_variable_returns_semantic_error_instead_of_panicking() {
        let res = analyze_source(
            "fn foo() -> int { return 1; } fn main() -> int { let foo = 1; return foo(); }",
        );
        assert!(
            matches!(res, Err(errs) if matches!(errs.as_slice(), [SemanticError::SymbolNotDefined(_)]))
        );
    }

    #[test]
    fn using_function_as_variable_returns_semantic_error_instead_of_panicking() {
        let res = analyze_source("fn foo() -> int { return 1; } fn main() -> int { return foo; }");
        assert!(
            matches!(res, Err(errs) if matches!(errs.as_slice(), [SemanticError::UnknownVariableInExpr(_, _)]))
        );
    }

    #[test]
    fn local_variable_can_shadow_function_name_when_used_as_variable() {
        let res = analyze_source(
            "fn foo() -> int { return 1; } fn main() -> int { let foo = 2; return foo; }",
        );
        assert!(res.is_ok());
    }
}
