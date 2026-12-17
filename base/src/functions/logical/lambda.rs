use crate::{
    calc_result::CalcResult,
    expressions::{
        parser::{NamedVariable, Node},
        token::Error,
        types::CellReferenceIndex,
    },
    model::Model,
};

use super::r#let::assign_variable_ids;
use crate::evaluation::{stack_address, LambdaCalls};

/// How deep the calls of lambdas in one formula may go, as in Excel.
const MAX_LAMBDA_CALLS: usize = 1024;
/// The stack that lambdas may take of the thread that evaluates: some tens of
/// calls, and less than is left of the smallest common stack (2 MB) by what
/// evaluates the formula.
#[cfg(not(target_arch = "wasm32"))]
const LAMBDA_STACK: usize = 256 * 1024;
#[cfg(target_arch = "wasm32")]
const LAMBDA_STACK: usize = 512 * 1024;
/// The stack of the calls below those, reserved and not taken until it is used,
/// and what is spared of it for the call that finds it full.
const APART_STACK: usize = 64 * 1024 * 1024;
const APART_SPARE: usize = 2 * 1024 * 1024;

impl<'a> Model<'a> {
    /// Evaluates the body of a named lambda with the given call-site argument nodes.
    /// Optional parameters not covered by call_args receive EmptyArg.
    pub(crate) fn call_lambda(
        &mut self,
        lambda_result: CalcResult,
        call_args: &[Node],
        cell: CellReferenceIndex,
    ) -> CalcResult {
        let (parameters, body) = match lambda_result {
            CalcResult::Lambda(id) => match self.lambdas.get(&id) {
                Some(l) => l.clone(),
                None => {
                    return CalcResult::new_error(
                        Error::NAME,
                        cell,
                        "Lambda not found in store".to_string(),
                    )
                }
            },
            other if other.is_error() => return other,
            _ => return CalcResult::new_error(Error::VALUE, cell, "Expected a LAMBDA".to_string()),
        };

        if let Err(e) = check_arg_count(&parameters, call_args.len(), cell) {
            return e;
        }

        let mut patched_body = body;
        let mut bound_ids: Vec<usize> = Vec::with_capacity(parameters.len());

        for param in &parameters {
            let raw_id = self.get_next_variable_id();
            assign_variable_ids(&mut patched_body, &param.name, raw_id as u32);
            bound_ids.push(raw_id);
        }

        for (i, raw_id) in bound_ids.iter().enumerate() {
            // A reference is passed as a reference, also to a single cell:
            // the parameter can then go where a reference is wanted, as in
            // LAMBDA(x, MAX(x))(A1), where the text in A1 does not count
            let val = if i < call_args.len() {
                self.evaluate_node_with_reference(&call_args[i], cell)
            } else {
                CalcResult::EmptyArg
            };
            self.variable_stack.insert(*raw_id, val);
        }

        let result = self.evaluate_body(&patched_body, cell);

        for raw_id in bound_ids {
            self.variable_stack.remove(&raw_id);
        }

        result
    }

    /// The value of the body of a lambda that is called. A lambda may call
    /// itself, and each call takes stack: with more of it than `LAMBDA_STACK`
    /// the body goes on with a stack of its own, and a lambda that calls itself
    /// more than `MAX_LAMBDA_CALLS` deep, or past that stack, is an error.
    fn evaluate_body(&mut self, body: &Node, cell: CellReferenceIndex) -> CalcResult {
        let here = stack_address();
        let calls = self.evaluation.lambda_calls;
        if calls.depth == 0 {
            self.evaluation.lambda_calls.base = here;
        }
        let used = self.evaluation.lambda_calls.base.abs_diff(here);
        if calls.depth >= MAX_LAMBDA_CALLS || calls.apart && used > APART_STACK - APART_SPARE {
            return too_many_calls(cell);
        }
        self.evaluation.lambda_calls.depth += 1;
        let result = if used > LAMBDA_STACK && !calls.apart {
            self.evaluate_body_apart(body, cell)
        } else {
            self.evaluate_node_in_context(body, cell)
        };
        self.evaluation.lambda_calls = LambdaCalls {
            depth: calls.depth,
            ..self.evaluation.lambda_calls
        };
        result
    }

    /// The body evaluated on a thread of its own, for its stack. Where there
    /// are no threads it is an error.
    fn evaluate_body_apart(&mut self, body: &Node, cell: CellReferenceIndex) -> CalcResult {
        let calls = self.evaluation.lambda_calls;
        self.evaluation.lambda_calls.apart = true;
        let result = std::thread::scope(|scope| {
            let evaluate = || {
                self.evaluation.lambda_calls.base = stack_address();
                self.evaluate_node_in_context(body, cell)
            };
            let thread = std::thread::Builder::new()
                .stack_size(APART_STACK)
                .spawn_scoped(scope, evaluate);
            match thread.map(|thread| thread.join()) {
                Ok(Ok(result)) => result,
                Ok(Err(panic)) => std::panic::resume_unwind(panic),
                Err(_) => too_many_calls(cell),
            }
        });
        self.evaluation.lambda_calls = calls;
        result
    }

    /// Like `call_lambda` but accepts already-evaluated `CalcResult` values instead of `Node`s.
    /// Optional parameters not covered by `values` receive EmptyArg.
    pub(crate) fn call_lambda_with_values(
        &mut self,
        lambda_result: CalcResult,
        values: Vec<CalcResult>,
        cell: CellReferenceIndex,
    ) -> CalcResult {
        let (parameters, body) = match lambda_result {
            CalcResult::Lambda(id) => match self.lambdas.get(&id) {
                Some(l) => l.clone(),
                None => {
                    return CalcResult::new_error(
                        Error::NAME,
                        cell,
                        "Lambda not found in store".to_string(),
                    )
                }
            },
            other if other.is_error() => return other,
            _ => return CalcResult::new_error(Error::VALUE, cell, "Expected a LAMBDA".to_string()),
        };

        if let Err(e) = check_arg_count(&parameters, values.len(), cell) {
            return e;
        }

        let mut patched_body = body;
        let mut bound_ids: Vec<usize> = Vec::with_capacity(parameters.len());

        for param in &parameters {
            let raw_id = self.get_next_variable_id();
            assign_variable_ids(&mut patched_body, &param.name, raw_id as u32);
            bound_ids.push(raw_id);
        }

        for (i, raw_id) in bound_ids.iter().enumerate() {
            let val = if i < values.len() {
                values[i].clone()
            } else {
                CalcResult::EmptyArg
            };
            self.variable_stack.insert(*raw_id, val);
        }

        let result = self.evaluate_body(&patched_body, cell);

        for raw_id in bound_ids {
            self.variable_stack.remove(&raw_id);
        }

        result
    }

    pub(crate) fn fn_lambda(&mut self, args: &[Node], cell: CellReferenceIndex) -> CalcResult {
        // Reached when LAMBDA is stored as FunctionKind::Lambda (e.g. imported from xlsx).
        if args.is_empty() {
            return CalcResult::new_args_number_error(cell);
        }
        let last = args.len() - 1;
        let body = args[last].clone();
        let parameters: Vec<NamedVariable> = args[..last]
            .iter()
            .filter_map(|n| {
                if let Node::NamedVariableKind { name, id } = n {
                    let (clean, is_optional) = if let Some(s) = name.strip_prefix("_xlop.") {
                        (s.to_string(), true)
                    } else if let Some(s) = name.strip_prefix("_xlpm.") {
                        (s.to_string(), false)
                    } else {
                        (name.clone(), false)
                    };
                    Some(NamedVariable {
                        name: clean,
                        id: *id,
                        is_optional,
                    })
                } else {
                    None
                }
            })
            .collect();

        let id = self.get_next_lambda_id();
        self.lambdas.insert(id, (parameters, body));
        CalcResult::Lambda(id)
    }
}

fn too_many_calls(cell: CellReferenceIndex) -> CalcResult {
    CalcResult::new_error(
        Error::NUM,
        cell,
        "A LAMBDA calls itself too many times".to_string(),
    )
}

fn check_arg_count(
    parameters: &[NamedVariable],
    provided: usize,
    cell: CellReferenceIndex,
) -> Result<(), CalcResult> {
    let required = parameters.iter().filter(|p| !p.is_optional).count();
    let total = parameters.len();
    if provided < required || provided > total {
        let msg = if required == total {
            format!("LAMBDA expected {} argument(s), got {}", total, provided)
        } else {
            format!(
                "LAMBDA expected between {} and {} argument(s), got {}",
                required, total, provided
            )
        };
        Err(CalcResult::new_error(Error::VALUE, cell, msg))
    } else {
        Ok(())
    }
}
